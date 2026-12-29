use super::field_trait_bindings::FieldTraitBindings;
use super::private_structs::PrivateStructs;
use crate::core::{BindingId, FieldLabel};
use crate::types::declarations::Declarations;

pub(in crate::types) struct SharedFields<'c> {
    traits: &'c FieldTraitBindings,
    private_structs: &'c PrivateStructs,
}

impl<'c> SharedFields<'c> {
    pub(in crate::types) fn new(declarations: &'c Declarations) -> Self {
        Self {
            traits: declarations.traits().rust_paths().field_traits().bindings(),
            private_structs: &declarations.types().private_structs,
        }
    }

    pub(in crate::types) fn trait_for(&self, label: &FieldLabel) -> Option<BindingId> {
        let shared = self.traits.shared(&label.name)?;
        (shared.is_shared_for(label, self.private_structs)).then(|| shared.trait_binding())
    }

    pub(in crate::types) fn may_be_hidden_from(&self, label: &FieldLabel) -> bool {
        (self.traits.shared(&label.name))
            .is_some_and(|shared| shared.may_be_hidden_from(label, self.private_structs))
    }
}
