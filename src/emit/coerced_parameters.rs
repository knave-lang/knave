use super::argument_role::ArgumentRole;
use super::plan::EmitPlan;
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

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
            TypedExprKind::Leaf(TypedLeaf::Global(_, _)) => {
                self.declares_concrete_parameter(callee, position)
            }
            _ => true,
        }
    }

    pub(super) fn declares_concrete_parameter(&self, callee: &TypedExpr, position: usize) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = &callee.kind else {
            return false;
        };
        self.plan
            .definitions
            .get(*function)
            .and_then(|definition| definition.scheme.body.parameters()?.get(position))
            .is_some_and(Type::is_concrete)
    }
}
