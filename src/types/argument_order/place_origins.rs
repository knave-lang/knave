use super::loan_place::LoanPlace;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct PlaceOrigins;

impl PlaceOrigins {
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
