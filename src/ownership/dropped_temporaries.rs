use super::borrowed_parameters::BorrowedParameters;
use super::dropped_value::DroppedValue;
use super::unpromoted_values::UnpromotedValues;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

pub(super) struct DroppedTemporaries<'e> {
    parameters: BorrowedParameters<'e>,
    unpromoted: UnpromotedValues<'e>,
}

impl<'e> DroppedTemporaries<'e> {
    pub(super) fn new(
        enclosing_functions: Vec<&'e TypedLambda>,
        unpromoted: UnpromotedValues<'e>,
    ) -> Self {
        Self {
            parameters: BorrowedParameters::new(enclosing_functions),
            unpromoted,
        }
    }

    pub(super) fn lent_to_a_call(&self, lent: &TypedExpr) -> Option<DroppedValue> {
        if self.parameters.are_yielded_by(lent) {
            return None;
        }
        match &lent.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if owner.ty.is_reference() || lent.ty.is_held_as_view() =>
            {
                None
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_to_a_call(owner),
            _ => self.unpromoted.dropped_temporary(lent),
        }
    }
}
