use rustc_hash::{FxHashMap, FxHashSet};

use super::reader_pool::ReaderPool;
use crate::core::BindingId;
use crate::types::ty::GenericId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::types::field_copies) enum SpreadStep {
    Function(BindingId),
    Pool(ReaderPool),
    OwnerFromCaller(BindingId, GenericId),
    ReadToReceiver(GenericId),
}

#[derive(Default)]
pub(in crate::types::field_copies) struct SpreadLinks {
    next: FxHashMap<SpreadStep, FxHashSet<SpreadStep>>,
}

impl SpreadLinks {
    pub(in crate::types::field_copies) fn link(&mut self, from: SpreadStep, to: SpreadStep) {
        self.next.entry(from).or_default().insert(to);
    }

    pub(in crate::types::field_copies) fn reversed(&self) -> Self {
        let mut reversed = Self::default();
        for (from, reached) in &self.next {
            for to in reached {
                reversed.link(*to, *from);
            }
        }
        reversed
    }

    pub(in crate::types::field_copies) fn functions_from(
        &self,
        starts: impl IntoIterator<Item = BindingId>,
    ) -> FxHashSet<BindingId> {
        let steps = self.steps_from(starts.into_iter().map(SpreadStep::Function));
        (steps.into_iter())
            .filter_map(|step| match step {
                SpreadStep::Function(function) => Some(function),
                _ => None,
            })
            .collect()
    }

    fn steps_from(&self, starts: impl Iterator<Item = SpreadStep>) -> FxHashSet<SpreadStep> {
        let mut reached = FxHashSet::default();
        let mut pending: Vec<SpreadStep> = starts.collect();
        while let Some(step) = pending.pop() {
            if reached.insert(step) {
                pending.extend(self.next.get(&step).into_iter().flatten());
            }
        }
        reached
    }

    #[cfg(test)]
    pub(in crate::types::field_copies) fn count(&self) -> usize {
        self.next.values().map(FxHashSet::len).sum()
    }
}
