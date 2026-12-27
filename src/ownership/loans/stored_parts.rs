use crate::core::{BindingId, FieldLabel};
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct StoredParts<'r> {
    types: &'r TypeDeclarations,
}

impl<'r> StoredParts<'r> {
    pub fn new(types: &'r TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn are_borrowed_by(&self, read: &TypedExpr) -> bool {
        matches!(
            &read.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if read.ty.is_reference() && !self.are_shared_in(&owner.ty, label)
        )
    }

    pub fn are_references_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        self.stored_part(owner, label)
            .is_some_and(|part| part.is_reference())
    }

    pub fn are_shared_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        matches!(self.stored_part(owner, label), Some(Type::Ref(..)))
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
