use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_key::CopyKey;
use crate::core::BindingId;

#[derive(Default)]
pub struct CheckedBindings {
    by_key: FxHashMap<CopyKey, BindingId>,
}

impl CheckedBindings {
    pub(super) fn add(&mut self, key: CopyKey, copy: BindingId) {
        self.by_key.insert(key, copy);
    }

    pub fn readers(&self) -> FxHashSet<BindingId> {
        self.by_key.keys().map(CopyKey::reader).collect()
    }

    pub(super) fn in_binding_order(&self) -> Vec<(CopyKey, BindingId)> {
        let mut copies: Vec<(CopyKey, BindingId)> = (self.by_key.iter())
            .map(|(key, copy)| (key.clone(), *copy))
            .collect();
        copies.sort_unstable_by_key(|(_, copy)| *copy);
        copies
    }
}
