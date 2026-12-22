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
            (0..root.ty.reference_depth()).fold(held, |held, _| held.referent())
        } else {
            held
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
