use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedBlock, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct PassedCall<'e> {
    pub callee: &'e TypedExpr,
    pub arguments: &'e [TypedArgument],
}

impl<'e> PassedCall<'e> {
    pub fn of(expr: &'e TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments) => Some(Self { callee, arguments }),
            TypedExprKind::Assign(assignment) => Some(Self {
                callee: &assignment.template,
                arguments: &assignment.arguments,
            }),
            _ => None,
        }
    }

    pub fn immediate_body(self) -> Option<&'e TypedBlock> {
        match &self.callee.kind {
            TypedExprKind::Fn(lambda) => Some(&lambda.body),
            _ => None,
        }
    }

    pub fn parameter(self, position: usize) -> Option<&'e Type> {
        self.callee.ty.parameters()?.get(position)
    }
}
