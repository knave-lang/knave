use super::holdings::Holdings;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct StoredReferences<'p> {
    program: &'p TypedProgram,
}

impl<'p> StoredReferences<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn are_read_through(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.are_stored_in(&owner.ty, &label.name) || self.are_read_through(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    pub fn held_by(&self, read: &TypedExpr, root: &TypedExpr, held: Holdings) -> Holdings {
        if self.are_copied_by(read) {
            Self::beneath_references(&root.ty, held)
        } else {
            held
        }
    }

    fn beneath_references(ty: &Type, held: Holdings) -> Holdings {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                Self::beneath_references(inner, held.referent())
            }
            _ => held,
        }
    }

    fn are_copied_by(&self, read: &TypedExpr) -> bool {
        matches!(
            (&read.kind, &read.ty),
            (TypedExprKind::Struct(TypedStructExpr::Field(owner, label)), Type::Ref(..))
                if self.are_stored_in(&owner.ty, &label.name)
        )
    }

    fn are_stored_in(&self, owner: &Type, field: &str) -> bool {
        self.program
            .declarations
            .types()
            .structs()
            .behind(owner)
            .is_some_and(|found| found.definition.holds_reference_in(field, found.arguments))
    }
}
