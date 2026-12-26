use crate::core::{BindingId, FieldLabel};
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct StoredParts<'r> {
    types: &'r TypeDeclarations,
}

impl<'r> StoredParts<'r> {
    pub fn new(types: &'r TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn are_references_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        self.part(owner, label)
            .is_some_and(|part| part.is_reference())
    }

    pub fn are_shared_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        matches!(self.part(owner, label), Some(Type::Ref(..)))
    }

    pub fn give_a_shared_reference_to(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.are_shared_in(&owner.ty, label)
            }
            _ => false,
        }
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

    pub fn part(&self, owner: &Type, label: &FieldLabel) -> Option<Type> {
        PartTypes::new(self.types).at(Self::behind_references(owner), label)
    }
}
