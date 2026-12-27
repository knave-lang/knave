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

    pub(super) fn since(&self, before: &Self) -> Self {
        Self {
            calls: Self::added_since(&self.calls, &before.calls),
            uses: Self::added_since(&self.uses, &before.uses),
        }
    }

    pub(super) fn used(&self) -> impl Iterator<Item = BindingId> {
        (self.uses.iter())
            .filter(|(_, uses)| **uses > 0)
            .map(|(parameter, _)| *parameter)
    }

    pub(super) fn calls(&self, parameter: BindingId) -> bool {
        (self.calls.get(&parameter)).is_some_and(|calls| *calls > 0)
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

    fn added_since(
        counts: &FxHashMap<BindingId, usize>,
        before: &FxHashMap<BindingId, usize>,
    ) -> FxHashMap<BindingId, usize> {
        counts
            .iter()
            .map(|(parameter, count)| {
                let earlier = before.get(parameter).copied().unwrap_or(0);
                (*parameter, count.saturating_sub(earlier))
            })
            .collect()
    }
}
