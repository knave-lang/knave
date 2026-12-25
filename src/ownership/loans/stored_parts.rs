use crate::core::{BindingId, FieldLabel};
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations};

pub struct StoredParts<'r> {
    types: &'r TypeDeclarations,
}

impl<'r> StoredParts<'r> {
    pub fn new(types: &'r TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn are_references_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        self.stored_part(owner, label)
            .is_some_and(|part| part.is_reference())
    }

    pub fn shared_reference_in(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        self.stored_part(owner, label)
            .filter(|part| matches!(part, Type::Ref(..)))
    }

    pub fn are_views_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        self.stored_part(owner, label)
            .is_some_and(|part| part.is_held_as_view())
    }

    pub fn struct_behind(&self, owner: &Type) -> Option<BindingId> {
        self.types
            .structs()
            .behind(owner)
            .map(|found| found.binding)
    }

    pub fn behind_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::behind_references(inner),
            _ => ty,
        }
    }

    fn stored_part(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        PartTypes::new(self.types).at(Self::behind_references(owner), label)
    }
}
