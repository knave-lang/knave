use super::argument_role::ArgumentRole;
use super::declared_parameters::DeclaredParameters;
use super::plan::EmitPlan;
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct CoercedParameters<'a> {
    declared: DeclaredParameters<'a>,
}

impl<'a> CoercedParameters<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            declared: DeclaredParameters::new(program, plan),
        }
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
        (self.declared.of_definition(*function))
            .get(position)
            .is_some_and(Type::is_concrete)
    }
}
