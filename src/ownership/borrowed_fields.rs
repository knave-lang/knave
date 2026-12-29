use super::loan_slots::{CrossedReferences, StoredParts};
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

pub(super) struct BorrowedFields<'a> {
    parts: StoredParts<'a>,
}

impl<'a> BorrowedFields<'a> {
    pub(super) fn new(types: &'a TypeDeclarations) -> Self {
        Self {
            parts: StoredParts::new(types),
        }
    }

    pub(super) fn include(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.is_shared(owner),
            _ => false,
        }
    }

    fn is_shared(&self, owner: &TypedExpr) -> bool {
        match &owner.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(outer, label)) => {
                self.parts.are_shared_in(&outer.ty, label) || self.is_shared(outer)
            }
            _ => CrossedReferences::of(&owner.ty).include_a_shared_one(),
        }
    }

    pub(super) fn lends(&self, read: &TypedExpr) -> bool {
        matches!(read.ty, Type::Ref(..)) && self.parts.are_borrowed_by(read)
    }

    pub(super) fn owner_lent_by<'e>(&self, read: &'e TypedExpr) -> Option<&'e TypedExpr> {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) if self.lends(read) => self
                .owner_lent_by(owner)
                .or_else(|| (!owner.ty.is_reference()).then_some(owner)),
            _ => None,
        }
    }
}
