use rustc_hash::FxHashMap;

use super::copy_key::CopyKey;
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::unborrowed::Unborrowed;

#[derive(Default)]
pub(in crate::types) struct CopiedBindings {
    copies: FxHashMap<CopyKey, BindingId>,
    keys: FxHashMap<BindingId, CopyKey>,
}

impl CopiedBindings {
    pub(super) fn add(&mut self, key: CopyKey, copy: BindingId) {
        self.copies.insert(key.clone(), copy);
        self.keys.insert(copy, key);
    }

    pub(super) fn binding_of(&self, key: &CopyKey) -> Option<BindingId> {
        self.copies.get(key).copied()
    }

    pub(in crate::types) fn key_of(&self, copy: BindingId) -> Option<&CopyKey> {
        self.keys.get(&copy)
    }

    pub(in crate::types) fn reader_of(&self, function: BindingId) -> BindingId {
        self.key_of(function).map_or(function, |key| key.reader())
    }

    pub(in crate::types) fn lent_to<'t>(&self, function: BindingId, lent: &'t Type) -> &'t Type {
        let owner = Unborrowed::of(lent);
        let copied = self.key_of(function);
        if copied.is_some_and(|key| key.owners().contains(owner)) {
            owner
        } else {
            lent
        }
    }
}
