use super::changed_places::ChangedPlaces;
use super::loans::LoanPlace;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct PlaceOrigins;

impl PlaceOrigins {
    pub fn changed_by(expr: &TypedExpr) -> Vec<BindingId> {
        ChangedPlaces::of(expr)
            .into_iter()
            .flat_map(Self::of)
            .map(|origin| origin.root())
            .collect()
    }

    pub fn of(place: &TypedExpr) -> Vec<LoanPlace> {
        if let Some(origin) = LoanPlace::of(place) {
            return vec![origin];
        }
        match &place.kind {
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
