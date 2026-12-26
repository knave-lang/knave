use super::CalledOperation;
use crate::types::typed::{TypedArm, TypedExpr, TypedExprKind, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct EarlyExits<'e> {
    program: &'e TypedProgram,
}

impl<'e> EarlyExits<'e> {
    pub(super) fn new(program: &'e TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn may_happen_in_an_arm(&self, arms: &[TypedArm]) -> bool {
        arms.iter()
            .flat_map(|arm| arm.body.expressions())
            .any(|expr| self.may_happen_in(expr))
    }

    pub(super) fn may_happen_in(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Try { .. } => true,
            TypedExprKind::Fn(_) | TypedExprKind::Infer(_) => false,
            TypedExprKind::Leaf(_) => CalledOperation::of(self.program, expr).may_exit_early(),
            _ => expr
                .children()
                .into_iter()
                .any(|child| self.may_happen_in(child)),
        }
    }
}
