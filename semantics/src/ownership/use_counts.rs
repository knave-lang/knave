use rustc_hash::FxHashMap;

use super::joined_map::JoinedMap;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Clone, Default)]
pub(super) struct UseCounts {
    calls: FxHashMap<BindingId, usize>,
    uses: FxHashMap<BindingId, usize>,
}

impl UseCounts {
    pub(super) fn record_call(&mut self, parameter: BindingId) {
        *self.calls.entry(parameter).or_insert(0) += 1;
        self.record_use(parameter);
    }

    pub(super) fn record_use(&mut self, parameter: BindingId) {
        *self.uses.entry(parameter).or_insert(0) += 1;
    }

    pub(super) fn combine_with(&mut self, other: Self, combine: fn(usize, usize) -> usize) {
        self.calls.combine_with(other.calls, combine);
        self.uses.combine_with(other.uses, combine);
    }

    pub(super) fn used(&self) -> impl Iterator<Item = BindingId> {
        self.uses.keys().copied()
    }

    pub(super) fn calls(&self, parameter: BindingId) -> bool {
        self.calls.contains_key(&parameter)
    }

    pub(super) fn forget(&mut self, parameter: BindingId) {
        self.calls.remove(&parameter);
        self.uses.remove(&parameter);
    }

    pub(super) fn call_kind(&self, parameter: BindingId) -> Option<ClosureKind> {
        let calls = self.calls.get(&parameter).copied().unwrap_or(0);
        let uses = self.uses.get(&parameter).copied().unwrap_or(0);
        match (calls, uses) {
            (0, _) => None,
            (_, 1) => Some(ClosureKind::FnOnce),
            _ => Some(ClosureKind::FnMut),
        }
    }
}
