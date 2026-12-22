use super::bound_literal::BoundLiteral;
use super::plan::EmitPlan;
use super::written_type_call::WrittenTypeCall;
use crate::types::TypedExpr;

pub(super) struct BoundValue<'p> {
    plan: &'p EmitPlan<'p>,
}

impl<'p> BoundValue<'p> {
    pub(super) fn new(plan: &'p EmitPlan<'p>) -> Self {
        Self { plan }
    }

    pub(super) fn emitted_alone<'e>(&self, block: &'e TypedExpr) -> Option<&'e TypedExpr> {
        BoundLiteral::of(block).or_else(|| WrittenTypeCall::new(self.plan).with_fixed_type(block))
    }
}
