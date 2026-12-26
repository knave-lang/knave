use super::declaring_structs::DeclaringStructs;
use super::field_owner_problems::FieldOwnerProblems;
use super::field_visibility::FieldVisibility;
use super::guarded_read::GuardedRead;
use super::shared_fields::SharedFields;
use crate::core::{BindingArena, BindingId, FieldLabel, TypeBinder};
use crate::diagnostic::Diagnostic;
use crate::types::declarations::Declarations;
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
            let owner = self.bindings.get(*owner).name();
            return FieldOwnerProblems::unshared_written(field, owner);
        }
        let visibility = FieldVisibility::new(self.declarations, self.bindings);
        (visibility.refusal_of_hidden_declarer(&[field])).unwrap_or_else(|| {
            FieldOwnerProblems::undeclared_written(field, visibility.closest_field(field))
        })
    }

    pub(in crate::types) fn guarded_reads(
        &self,
        binder: &TypeBinder,
        variable: GenericId,
    ) -> Vec<GuardedRead> {
        let shared = SharedFields::new(self.declarations);
        (binder.bounds.iter())
            .filter_map(|bound| bound.field.as_ref())
            .filter(|field| shared.may_be_hidden_from(field))
            .map(|field| GuardedRead::new(Type::Generic(variable), field.clone()))
            .collect()
    }
}
