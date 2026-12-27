use super::argument_role::ArgumentRole;
use super::function_holder::FunctionHolder;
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
        (self.declared_parameter(callee, position)).is_some_and(Type::is_concrete)
    }

    pub(super) fn declares_a_function(&self, holder: &FunctionHolder) -> bool {
        (self.declared_parameter(holder.callee(), holder.position()))
            .is_none_or(Type::holds_function)
    }

    pub(super) fn type_with_its_borrow(&self, holder: &FunctionHolder) -> Type {
        let parameter = holder.parameter();
        match self.declared_parameter(holder.callee(), holder.position()) {
            Some(declared) if declared.is_reference() && !parameter.is_reference() => {
                declared.map_parts(|_| parameter.clone())
            }
            _ => parameter,
        }
    }

    fn declared_parameter(&self, callee: &TypedExpr, position: usize) -> Option<&'a Type> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = &callee.kind else {
            return None;
        };
        let definition = self.plan.definition(*function)?;
        definition.scheme.body.parameters()?.get(position)
    }
}
