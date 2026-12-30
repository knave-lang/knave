use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::{TypedDefinition, TypedExpr, TypedLambda};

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
    pub fn of_function(definition: &'p TypedDefinition) -> Option<Self> {
        let function = definition.with_lambda()?.1;
        let value = function.body.tail()?;
        let written = definition.scheme.body.function_result()?;
        Some(Self {
            function,
            value,
            wanted: CoercedReferences::between(&value.ty, written).behind(&WantedSlots::all()),
            result: ResultType::WrittenInRust,
        })
    }

    pub fn of_closure(closure: &'p TypedLambda) -> Option<Self> {
        Some(Self {
            function: closure,
            value: closure.body.tail()?,
            wanted: WantedSlots::all(),
            result: ResultType::InferredByRust,
        })
    }
}
