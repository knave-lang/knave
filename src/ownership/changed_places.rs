use crate::core::BindingId;
use crate::types::{ChangedRoot, PassedCall, PlaceOrigins, TypedExpr};

pub struct ChangedPlaces;

impl ChangedPlaces {
    pub fn of(expr: &TypedExpr) -> Vec<&TypedExpr> {
        match PassedCall::of(expr) {
            Some(call) => Self::passed_to(&call),
            None => ChangedRoot::written_loan(expr).into_iter().collect(),
        }
    }

    pub fn roots_of(expr: &TypedExpr) -> Vec<BindingId> {
        (Self::of(expr).into_iter())
            .flat_map(PlaceOrigins::of)
            .map(|origin| origin.root())
            .collect()
    }

    fn passed_to<'e>(PassedCall { callee, arguments }: &PassedCall<'e>) -> Vec<&'e TypedExpr> {
        let parameters = callee.ty.parameters().unwrap_or_default();
        arguments
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                ChangedRoot::place_changed_by(argument, parameters.get(position))
            })
            .collect()
    }
}
