use std::mem;

use rustc_hash::{FxHashMap, FxHashSet};

use super::joined_map::JoinedMap;
use super::kept_passes::KeptPasses;
use super::received::Received;
use super::takers::SettledKind;
use super::use_counts::UseCounts;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Default)]
pub(super) struct ParameterUses<'p> {
    kept_passes: KeptPasses<'p>,
    counts: UseCounts,
    pass_limits: FxHashMap<BindingId, ClosureKind>,
    kept: FxHashSet<BindingId>,
    settled: FxHashMap<BindingId, SettledKind>,
}

impl<'p> ParameterUses<'p> {
    pub(super) fn settled_under(
        kept_passes: KeptPasses<'p>,
        record: impl FnOnce(&mut Self),
    ) -> FxHashMap<BindingId, SettledKind> {
        let mut uses = Self::under(kept_passes);
        record(&mut uses);
        uses.settled
    }

    fn under(kept_passes: KeptPasses<'p>) -> Self {
        Self {
            kept_passes,
            ..Self::default()
        }
    }

    pub(super) fn record_call(&mut self, parameter: BindingId) {
        self.counts.record_call(parameter);
    }

    pub(super) fn record_kept_use(&mut self, parameter: BindingId) {
        self.counts.record_use(parameter);
        self.kept.insert(parameter);
    }

    pub(super) fn record_pass(&mut self, parameter: BindingId, received: Received) {
        self.counts.record_use(parameter);
        self.limit(
            parameter,
            self.kept_passes.allowed_kind(parameter, received),
        );
        if received.is_kept() {
            self.kept.insert(parameter);
        }
    }

    pub(super) fn add_branches<Branch>(
        &mut self,
        branches: impl IntoIterator<Item = Branch>,
        mut record: impl FnMut(Branch, &mut Self),
    ) {
        let mut joined = Self::default();
        for branch in branches {
            let mut uses = Self::under(self.kept_passes);
            record(branch, &mut uses);
            joined.combine_with(uses, usize::max);
        }
        self.combine_with(joined, usize::saturating_add);
    }

    pub(super) fn count_apart(&mut self, record: impl FnOnce(&mut Self)) -> UseCounts {
        let before = mem::take(&mut self.counts);
        record(self);
        mem::replace(&mut self.counts, before)
    }

    pub(super) fn add_counts(&mut self, counts: UseCounts) {
        self.counts.combine_with(counts, usize::saturating_add);
    }

    pub(super) fn record_callback(&mut self, body: UseCounts, received: Received) {
        if received.is_kept() {
            self.kept.extend(body.used());
        }
        match self.kept_passes.demanded_kind(received) {
            None | Some(ClosureKind::FnOnce) => {}
            Some(demanded) => self.repeat_as(body, demanded),
        }
    }

    fn repeat_as(&mut self, body: UseCounts, demanded: ClosureKind) {
        for parameter in body.used() {
            if self.is_raised_by_repeating(&body, parameter) {
                self.limit(parameter, demanded);
            }
        }
        self.add_counts(body);
    }

    fn is_raised_by_repeating(&self, body: &UseCounts, parameter: BindingId) -> bool {
        body.calls(parameter) || self.pass_limits.contains_key(&parameter)
    }

    pub(super) fn leave_local_closure(&mut self, closure: BindingId, body: UseCounts) {
        if self.kept.contains(&closure) {
            self.kept.extend(body.used());
        }
        match self.weakest_allowed_kind(closure) {
            None | Some(ClosureKind::FnOnce) => {}
            Some(ClosureKind::FnMut) => self.add_counts(body),
            Some(ClosureKind::Fn) => self.repeat_as(body, ClosureKind::Fn),
        }
        self.forget(closure);
    }

    pub(super) fn settle(&mut self, parameter: BindingId, strongest: ClosureKind) {
        let kind = self.kind(parameter).min(strongest);
        let settled = if self.kept_passes.follow_callers() && self.kept.contains(&parameter) {
            SettledKind::of_kept(kind)
        } else {
            SettledKind::of(kind)
        };
        (self.settled.entry(parameter))
            .and_modify(|known| *known = known.stronger(settled))
            .or_insert(settled);
        self.forget(parameter);
    }

    fn forget(&mut self, binding: BindingId) {
        self.counts.forget(binding);
        self.pass_limits.remove(&binding);
        self.kept.remove(&binding);
    }

    fn kind(&self, parameter: BindingId) -> ClosureKind {
        self.weakest_allowed_kind(parameter)
            .unwrap_or(ClosureKind::Fn)
    }

    fn limit(&mut self, parameter: BindingId, kind: ClosureKind) {
        let limit = self.pass_limits.entry(parameter).or_insert(kind);
        *limit = (*limit).min(kind);
    }

    fn combine_with(&mut self, other: Self, combine: fn(usize, usize) -> usize) {
        self.counts.combine_with(other.counts, combine);
        (self.pass_limits).combine_with(other.pass_limits, ClosureKind::min);
        self.kept.extend(other.kept);
        self.settled
            .combine_with(other.settled, SettledKind::stronger);
    }

    fn weakest_allowed_kind(&self, parameter: BindingId) -> Option<ClosureKind> {
        (self.pass_limits.get(&parameter).copied())
            .into_iter()
            .chain(self.counts.call_kind(parameter))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct UsesFixture;

    impl UsesFixture {
        const CALLBACK: BindingId = BindingId::from_index(1);

        fn passed_and_called() -> ParameterUses<'static> {
            let mut uses = ParameterUses::default();
            uses.record_call(Self::CALLBACK);
            uses.record_pass(Self::CALLBACK, Received::Stored);
            uses
        }

        fn remembers_nothing(uses: &ParameterUses<'_>) -> bool {
            uses.counts.used().next().is_none()
                && uses.counts.call_kind(Self::CALLBACK).is_none()
                && uses.pass_limits.is_empty()
                && uses.kept.is_empty()
        }
    }

    #[test]
    fn a_settled_parameter_leaves_no_use_behind() {
        let mut uses = UsesFixture::passed_and_called();
        uses.settle(UsesFixture::CALLBACK, ClosureKind::FnOnce);
        assert!(UsesFixture::remembers_nothing(&uses));
    }

    #[test]
    fn a_parameter_settled_in_a_branch_stays_settled_after_it() {
        let around = ParameterUses::settled_under(KeptPasses::OfAnyKind, |uses| {
            uses.add_branches([ClosureKind::Fn, ClosureKind::FnOnce], |strongest, uses| {
                uses.record_pass(UsesFixture::CALLBACK, Received::Stored);
                uses.settle(UsesFixture::CALLBACK, strongest);
            });
        });
        let settled = SettledKind::of_kept(ClosureKind::FnOnce);
        assert_eq!(around.get(&UsesFixture::CALLBACK), Some(&settled));
    }

    #[test]
    fn a_local_closure_leaves_no_use_behind() {
        let mut uses = UsesFixture::passed_and_called();
        uses.leave_local_closure(UsesFixture::CALLBACK, UseCounts::default());
        assert!(UsesFixture::remembers_nothing(&uses));
    }

    #[test]
    fn uses_counted_apart_stay_out_of_the_counts_around_them() {
        let mut uses = UsesFixture::passed_and_called();
        let apart = uses.count_apart(|uses| uses.record_call(UsesFixture::CALLBACK));
        assert_eq!(
            apart.call_kind(UsesFixture::CALLBACK),
            Some(ClosureKind::FnOnce)
        );
        assert_eq!(uses.counts.used().count(), 1);
        assert_eq!(
            uses.counts.call_kind(UsesFixture::CALLBACK),
            Some(ClosureKind::FnMut)
        );
    }
}
