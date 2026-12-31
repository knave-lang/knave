use super::walks::ReturningFunction;
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::{Type, TypedExpr, TypedLambda};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultType {
    WrittenInRust,
    InferredByRust,
}

pub struct ReturnedValue<'p> {
    pub function: &'p TypedLambda,
    pub value: &'p TypedExpr,
    pub wanted: WantedSlots,
    pub result: ResultType,
}

impl<'p> ReturnedValue<'p> {
    pub fn of(function: ReturningFunction<'p>) -> Option<Self> {
        let value = function.result()?;
        Some(match function.written_result() {
            Some(written) => Self::written_as(written, function.lambda(), value),
            None => Self::inferred(function.lambda(), value),
        })
    }

    fn written_as(written: &Type, function: &'p TypedLambda, value: &'p TypedExpr) -> Self {
        Self {
            function,
            value,
            wanted: CoercedReferences::between(&value.ty, written).behind(&WantedSlots::all()),
            result: ResultType::WrittenInRust,
        }
    }

    fn inferred(function: &'p TypedLambda, value: &'p TypedExpr) -> Self {
        Self {
            function,
            value,
            wanted: WantedSlots::all(),
            result: ResultType::InferredByRust,
        }
    }
}
