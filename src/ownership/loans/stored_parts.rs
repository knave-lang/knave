use super::loan_place::{LoanPlace, RootTie};
use crate::core::{BindingId, FieldLabel, ReferenceKind};
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct StoredParts<'r> {
    types: &'r TypeDeclarations,
}

impl<'r> StoredParts<'r> {
    pub fn new(types: &'r TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn are_read_through(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.are_references_in(&owner.ty, label) || self.are_read_through(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    pub fn place_of(&self, read: &TypedExpr) -> Option<LoanPlace> {
        let place = LoanPlace::of(read)?;
        Some(if self.are_reached_through(read) {
            place.tied(RootTie::Outlives)
        } else {
            place
        })
    }

    pub fn place_behind(&self, kind: ReferenceKind, lent: &TypedExpr) -> Option<LoanPlace> {
        let place = self.place_of(lent)?;
        let reborrows = kind == ReferenceKind::Mutable && matches!(lent.ty, Type::Mut(..));
        Some(if reborrows {
            place.tied(RootTie::Outlives)
        } else {
            place
        })
    }

    fn are_reached_through(&self, read: &TypedExpr) -> bool {
        matches!(
            &read.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) if self.are_read_through(owner)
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
