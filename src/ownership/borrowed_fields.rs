use super::part_types::PartTypes;
use crate::core::FieldLabel;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

pub(super) struct BorrowedFields<'a> {
    parts: PartTypes<'a>,
}

impl<'a> BorrowedFields<'a> {
    pub(super) fn new(types: &'a TypeDeclarations) -> Self {
        Self {
            parts: PartTypes::new(types),
        }
    }

    pub(super) fn include(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.lends_its_read(place, owner, label) || self.is_shared(owner)
            }
            _ => false,
        }
    }

    pub(super) fn lends(&self, read: &TypedExpr) -> bool {
        matches!(
            &read.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if self.lends_its_read(read, owner, label)
        )
    }

    pub(super) fn owner_lent_by<'e>(&self, read: &'e TypedExpr) -> Option<&'e TypedExpr> {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if self.lends_its_read(read, owner, label) =>
            {
                self.owner_lent_by(owner)
                    .or_else(|| (!owner.ty.is_reference()).then_some(owner))
            }
            _ => None,
        }
    }

    fn lends_its_read(&self, read: &TypedExpr, owner: &TypedExpr, label: &FieldLabel) -> bool {
        matches!(read.ty, Type::Ref(..)) && !self.stores_a_shared_reference(owner, label)
    }

    fn is_shared(&self, owner: &TypedExpr) -> bool {
        match &owner.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(outer, label)) => {
                self.stores_a_shared_reference(outer, label) || self.is_shared(outer)
            }
            _ => Self::crosses_a_shared_reference(&owner.ty),
        }
    }

    fn stores_a_shared_reference(&self, owner: &TypedExpr, label: &FieldLabel) -> bool {
        let stored = self.parts.at(Self::owned_type(&owner.ty), label);
        matches!(stored, Some(Type::Ref(..)))
    }

    fn owned_type(ty: &Type) -> &Type {
        if ty.is_reference() {
            Self::owned_type(ty.referent())
        } else {
            ty
        }
    }

    fn crosses_a_shared_reference(ty: &Type) -> bool {
        match ty {
            Type::Ref(..) => true,
            Type::Mut(_, inner) => Self::crosses_a_shared_reference(inner),
            _ => false,
        }
    }
}
