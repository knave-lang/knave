use rustc_hash::{FxHashMap, FxHashSet};

use super::joined_map::JoinedMap;
use super::kept_passes::KeptPasses;
use super::received::Received;
use super::required_kinds::RequiredKinds;
use super::use_counts::UseCounts;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Default)]
pub(super) struct ParameterUses<'p> {
    kept_passes: KeptPasses<'p>,
    counts: UseCounts,
    pass_limits: FxHashMap<BindingId, ClosureKind>,
    kept: FxHashSet<BindingId>,
}

impl<'p> ParameterUses<'p> {
    pub(super) fn under(kept_passes: KeptPasses<'p>) -> Self {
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

    pub(super) fn add_branches(&mut self, branches: impl IntoIterator<Item: FnOnce(&mut Self)>) {
        let mut joined = Self::default();
        for record_branch in branches {
            let mut branch = Self::under(self.kept_passes);
            record_branch(&mut branch);
            joined.combine_with(branch, usize::max);
        }
        self.combine_with(joined, usize::saturating_add);
    }

    pub(super) fn counts(&self) -> &UseCounts {
        &self.counts
    }

    pub(super) fn repeat(&mut self, body: UseCounts) {
        self.counts.combine_with(body, usize::saturating_add);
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
        self.repeat(body);
    }

    fn is_raised_by_repeating(&self, body: &UseCounts, parameter: BindingId) -> bool {
        body.calls(parameter) || self.pass_limits.contains_key(&parameter)
    }

    pub(super) fn repeat_local_closure(&mut self, closure: BindingId, body: UseCounts) {
        if self.kept.contains(&closure) {
            self.kept.extend(body.used());
        }
        match self.weakest_allowed_kind(closure) {
            None | Some(ClosureKind::FnOnce) => {}
            Some(ClosureKind::FnMut) => self.repeat(body),
            Some(ClosureKind::Fn) => self.repeat_as(body, ClosureKind::Fn),
        }
    }

    pub(super) fn require_in(
        &self,
        required: &mut RequiredKinds,
        parameter: BindingId,
        strongest: ClosureKind,
    ) {
        required.require(parameter, self.kind(parameter).min(strongest));
        if self.kept_passes.follow_callers() && self.kept.contains(&parameter) {
            required.keep(parameter);
        }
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
    }

    fn weakest_allowed_kind(&self, parameter: BindingId) -> Option<ClosureKind> {
        (self.pass_limits.get(&parameter).copied())
            .into_iter()
            .chain(self.counts.call_kind(parameter))
            .min()
    }
}
