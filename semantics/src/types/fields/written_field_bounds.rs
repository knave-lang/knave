use super::declaring_structs::DeclaringStructs;
use super::field_owner_problems::FieldOwnerProblems;
use super::field_visibility::FieldVisibility;
use super::possibly_private_read::PossiblyPrivateRead;
use super::shared_fields::SharedFields;
use crate::core::{BindingArena, BindingId, FieldLabel, TypeBinder};
use crate::diagnostic::Diagnostic;
use crate::types::declarations::Declarations;
use crate::types::problems::OwnerName;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct WrittenFieldBounds<'c> {
    declarations: &'c Declarations,
    bindings: &'c BindingArena,
}

impl<'c> WrittenFieldBounds<'c> {
    pub(in crate::types) fn new(
        declarations: &'c Declarations,
        bindings: &'c BindingArena,
    ) -> Self {
        Self {
            declarations,
            bindings,
        }
    }

    pub(in crate::types) fn trait_of(&self, field: &FieldLabel) -> Result<BindingId, Diagnostic> {
        (SharedFields::new(self.declarations).trait_for(field))
            .ok_or_else(|| self.unregistered(field))
    }

    fn unregistered(&self, field: &FieldLabel) -> Diagnostic {
        let declaring = DeclaringStructs::of(self.declarations.types(), &[field]).seen();
        if let [owner] = declaring.as_slice() {
            let owner = OwnerName::of(self.bindings, *owner);
            return FieldOwnerProblems::unshared_written(field, &owner);
        }
        let visibility = FieldVisibility::new(self.declarations, self.bindings);
        FieldOwnerProblems::undeclared_written(field, visibility.closest_field(field))
    }

    pub(in crate::types) fn possibly_private_reads(
        &self,
        binder: &TypeBinder,
        variable: GenericId,
    ) -> Vec<PossiblyPrivateRead> {
        let shared = SharedFields::new(self.declarations);
        (binder.bounds.iter())
            .filter_map(|bound| bound.field.as_ref())
            .filter(|field| shared.may_be_hidden_from(field))
            .map(|field| PossiblyPrivateRead::new(Type::Generic(variable), field.clone()))
            .collect()
    }
}
