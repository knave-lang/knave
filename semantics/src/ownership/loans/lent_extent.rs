use crate::ownership::loan_slots::FieldReads;
use crate::types::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LentExtent {
    Place,
    Referent,
    CaptureThroughAReference,
}

impl LentExtent {
    pub fn of_argument(argument: &TypedArgument, fields: &FieldReads<'_>) -> Self {
        match argument.borrow {
            Borrow::Passthrough | Borrow::Reborrow => Self::Referent,
            _ => Self::of(&argument.value, fields),
        }
    }

    pub fn of_capture(read: &TypedExpr, fields: &FieldReads<'_>) -> Self {
        if fields.reads_through_a_stored_reference(read) {
            Self::CaptureThroughAReference
        } else {
            Self::Place
        }
    }

    pub fn of(lent: &TypedExpr, fields: &FieldReads<'_>) -> Self {
        match &lent.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if fields.reads_through_a_stored_reference(owner) =>
            {
                Self::Referent
            }
            _ => Self::Place,
        }
    }
}
