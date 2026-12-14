use super::argument_role::ArgumentRole;
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::types::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CoercedParameters<'a> {
    plan: &'a EmitPlan<'a>,
}

impl<'a> CoercedParameters<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self { plan }
    }

    pub(super) fn role(
        &self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> ArgumentRole {
        let borrowed = ArgumentRole::DerefCoerced.writes_borrow_prefix(argument);
        if borrowed && self.accepts_deref_coercion(callee, position) {
            ArgumentRole::DerefCoerced
        } else {
            ArgumentRole::Coerced
        }
    }

    fn accepts_deref_coercion(&self, callee: &TypedExpr, position: usize) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                self.declares_concrete_parameter(*function, position)
            }
            _ => true,
        }
    }

    fn declares_concrete_parameter(&self, function: BindingId, position: usize) -> bool {
        self.plan
            .definition(function)
            .and_then(|definition| definition.scheme.body.parameters()?.get(position))
            .is_some_and(|parameter| parameter.is_concrete())
    }
}
