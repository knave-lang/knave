use super::plan::EmitPlan;
use super::written_type_call::WrittenTypeCall;
use crate::types::constants::BoundLiteral;
use crate::types::{TypedExpr, TypedProgram};

pub(super) struct BoundValue<'p> {
    written_type_calls: WrittenTypeCall<'p>,
}

impl<'p> BoundValue<'p> {
    pub(super) fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            written_type_calls: WrittenTypeCall::new(program, plan),
        }
    }

    pub(super) fn emitted_alone<'e>(&self, block: &'e TypedExpr) -> Option<&'e TypedExpr> {
        BoundLiteral::of(block).or_else(|| self.written_type_calls.with_fixed_type(block))
    }
}
