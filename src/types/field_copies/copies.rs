use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_key::CopyKey;
use super::placed_copies::PlacedCopies;
use crate::core::BindingId;

#[derive(Default)]
pub struct FieldCopies {
    copied: FxHashSet<BindingId>,
    by_key: FxHashMap<CopyKey, BindingId>,
    pub placed: PlacedCopies,
}

impl FieldCopies {
    pub(super) fn new(copied: FxHashSet<BindingId>) -> Self {
        Self {
            copied,
            ..Self::default()
        }
    }

    pub(super) fn add(&mut self, key: CopyKey, copy: BindingId) {
        self.by_key.insert(key, copy);
    }

    pub fn is_copied(&self, reader: BindingId) -> bool {
        self.copied.contains(&reader)
    }

    pub fn replaces(&self, reader: BindingId) -> bool {
        self.by_key.keys().any(|key| key.reader == reader)
    }

    pub(super) fn find(&self, key: &CopyKey) -> Option<BindingId> {
        self.by_key.get(key).copied()
    }

    pub(super) fn copies(&self) -> FxHashSet<BindingId> {
        self.by_key.values().copied().collect()
    }

    pub(super) fn in_binding_order(&self) -> Vec<(CopyKey, BindingId)> {
        let mut copies: Vec<(CopyKey, BindingId)> = (self.by_key.iter())
            .map(|(key, copy)| (key.clone(), *copy))
            .collect();
        copies.sort_unstable_by_key(|(_, copy)| *copy);
        copies
    }
}
