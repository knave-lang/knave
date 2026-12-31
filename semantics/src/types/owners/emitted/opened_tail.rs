use crate::types::{
    TypedArgument, TypedArm, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedMatch, TypedProgram,
};

pub enum OpenedTail<'t> {
    Block(&'t TypedBlock),
    SureMatch(&'t TypedMatch, &'t TypedArm),
    InlineCall(&'t TypedLambda, &'t [TypedArgument]),
}

impl<'t> OpenedTail<'t> {
    pub fn of(tail: &'t TypedExpr, program: &TypedProgram) -> Option<Self> {
        match &tail.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => Some(Self::Block(block)),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                let arm = matched.sole_sure_arm(program)?;
                Some(Self::SureMatch(matched, arm))
            }
            TypedExprKind::Call(callee, arguments) => TypedLambda::inlinable_literal(callee)
                .map(|lambda| Self::InlineCall(lambda, arguments)),
            _ => None,
        }
    }
}
