use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Default)]
pub(super) struct HeldReferences {
    by_local: FxHashMap<BindingId, FxHashSet<BindingId>>,
    leaving: FxHashSet<BindingId>,
}

impl HeldReferences {
    pub(super) fn hold(&mut self, local: BindingId, references: FxHashSet<BindingId>) {
        if !references.is_empty() {
            self.by_local.entry(local).or_default().extend(references);
        }
    }

    pub(super) fn let_leave(&mut self, references: FxHashSet<BindingId>) {
        self.leaving.extend(references);
    }

    pub(super) fn count(&self) -> usize {
        self.leaving.len() + self.by_local.values().map(FxHashSet::len).sum::<usize>()
    }

    pub(super) fn held_by(&self, local: BindingId) -> FxHashSet<BindingId> {
        self.by_local.get(&local).cloned().unwrap_or_default()
    }

    pub(super) fn holders(&self) -> impl Iterator<Item = BindingId> {
        self.by_local.keys().copied()
    }

    pub(super) fn into_leaving(self) -> FxHashSet<BindingId> {
        self.leaving
    }
}
