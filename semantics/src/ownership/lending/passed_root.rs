use crate::core::{BindingId, ReferenceKind};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct PassedRoot;

impl PassedRoot {
    pub fn of(value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => Self::of(place),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(*local),
            _ => value.field_place().map(|place| place.root),
        }
    }
}
