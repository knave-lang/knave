use super::stored_references::StoredReferences;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LentExtent {
    Place,
    Referent,
    Capture,
}

impl LentExtent {
    pub fn of(lent: &TypedExpr, stored: &StoredReferences<'_>) -> Self {
        match &lent.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if stored.are_read_through(owner) =>
            {
                Self::Referent
            }
            _ => Self::Place,
        }
    }
}
