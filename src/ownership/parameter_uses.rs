use rustc_hash::FxHashMap;

use super::joined_map::JoinedMap;
use super::use_counts::UseCounts;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Default)]
pub(super) struct ParameterUses {
    counts: UseCounts,
    pass_limits: FxHashMap<BindingId, ClosureKind>,
    required: FxHashMap<BindingId, ClosureKind>,
}

impl ParameterUses {
    pub(super) fn record_call(&mut self, parameter: BindingId) {
        self.counts.record_call(parameter);
    }

    pub(super) fn record_use(&mut self, parameter: BindingId) {
        self.counts.record_use(parameter);
    }

    pub(super) fn record_pass(&mut self, parameter: BindingId, callee_kind: ClosureKind) {
        self.record_use(parameter);
        self.limit(parameter, callee_kind);
    }

    pub(super) fn require(&mut self, parameter: BindingId, kind: ClosureKind) {
        let current = self.required.entry(parameter).or_insert(ClosureKind::Fn);
        *current = (*current).max(kind);
    }

    pub(super) fn add_branches(&mut self, branches: impl IntoIterator<Item = Self>) {
        let mut joined = Self::default();
        for branch in branches {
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

    pub(super) fn repeat_as(&mut self, body: UseCounts, demanded: ClosureKind) {
        for parameter in body.used() {
            self.limit(parameter, demanded);
        }
        self.repeat(body);
    }

    pub(super) fn repeat_local_closure(&mut self, closure: BindingId, body: UseCounts) {
        match self.weakest_allowed_kind(closure) {
            None | Some(ClosureKind::FnOnce) => {}
            Some(ClosureKind::FnMut) => self.repeat(body),
            Some(ClosureKind::Fn) => self.repeat_as(body, ClosureKind::Fn),
        }
    }

    pub(super) fn kind(&self, parameter: BindingId) -> ClosureKind {
        let required = self
            .required
            .get(&parameter)
            .copied()
            .unwrap_or(ClosureKind::Fn);
        self.weakest_allowed_kind(parameter)
            .unwrap_or(ClosureKind::Fn)
            .max(required)
    }

    fn limit(&mut self, parameter: BindingId, kind: ClosureKind) {
        let limit = self.pass_limits.entry(parameter).or_insert(kind);
        *limit = (*limit).min(kind);
    }

    fn combine_with(&mut self, other: Self, combine: fn(usize, usize) -> usize) {
        self.counts.combine_with(other.counts, combine);
        (self.pass_limits).combine_with(other.pass_limits, ClosureKind::min);
        self.required.combine_with(other.required, ClosureKind::max);
    }

    fn weakest_allowed_kind(&self, parameter: BindingId) -> Option<ClosureKind> {
        (self.pass_limits.get(&parameter).copied())
            .into_iter()
            .chain(self.counts.call_kind(parameter))
            .min()
    }
}
