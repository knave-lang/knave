use super::loan_place::LoanPlace;
use super::stored_parts::StoredParts;
use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct FieldPath {
    crossed: Vec<ReferenceKind>,
    copies_its_value: bool,
}

impl FieldPath {
    pub fn of(field: &TypedExpr, stored: &StoredParts<'_>) -> Self {
        Self {
            crossed: Self::crossed_by_the_owner_of(field, stored),
            copies_its_value: !field.ty.is_reference() || Self::copies_a_reference(field, stored),
        }
    }

    pub fn copies_its_value(&self) -> bool {
        self.copies_its_value
    }

    pub fn crosses_a_reference(&self) -> bool {
        !self.crossed.is_empty()
    }

    pub fn layers_left_by_a_copy(&self) -> usize {
        self.crossed.len()
    }

    pub fn layers_left_by_a_borrow(&self) -> usize {
        self.crossed
            .iter()
            .rposition(|kind| *kind == ReferenceKind::Shared)
            .unwrap_or_default()
    }

    fn crossed_by_the_owner_of(field: &TypedExpr, stored: &StoredParts<'_>) -> Vec<ReferenceKind> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &field.kind else {
            return Vec::new();
        };
        let mut crossed = Self::crossed_by_the_owner_of(owner, stored);
        if LoanPlace::is_a_field_read(owner) && !Self::copies_a_reference(owner, stored) {
            return crossed;
        }
        crossed.extend(Self::references_around(&owner.ty));
        crossed
    }

    fn copies_a_reference(read: &TypedExpr, stored: &StoredParts<'_>) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                stored.are_shared_in(&owner.ty, label)
            }
            _ => false,
        }
    }

    fn references_around(ty: &Type) -> Vec<ReferenceKind> {
        let (kind, inner) = match ty {
            Type::Ref(_, inner) => (ReferenceKind::Shared, inner),
            Type::Mut(_, inner) => (ReferenceKind::Mutable, inner),
            _ => return Vec::new(),
        };
        let mut around = vec![kind];
        around.extend(Self::references_around(inner));
        around
    }
}
