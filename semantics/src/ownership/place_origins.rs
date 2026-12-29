use super::changed_places::ChangedPlaces;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub struct PlaceOrigins;

impl PlaceOrigins {
    pub fn changed_by(expr: &TypedExpr) -> Vec<BindingId> {
        ChangedPlaces::of(expr)
            .into_iter()
            .flat_map(Self::of)
            .collect()
    }

    fn of(place: &TypedExpr) -> Vec<BindingId> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => vec![*local],
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
            | TypedExprKind::Borrow(_, owner)
            | TypedExprKind::Deref(owner) => Self::of(owner),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).flat_map(Self::of).collect()
            }
            _ => Vec::new(),
        }
    }
}
