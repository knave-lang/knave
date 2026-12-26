use crate::types::{
    PassedCall, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedMatch,
};

#[derive(Clone, Copy)]
pub struct PathStep<'e> {
    form: &'e TypedExpr,
    item: &'e TypedExpr,
}

impl<'e> PathStep<'e> {
    pub fn first_of(path: &[&'e TypedExpr]) -> Self {
        Self {
            form: path[0],
            item: path[1],
        }
    }

    pub fn outer_call(self) -> Option<PassedCall<'e>> {
        PassedCall::of(self.form)
    }

    pub fn passed_argument(self) -> Option<(PassedCall<'e>, usize)> {
        let call = self.outer_call()?;
        let mut arguments = call.arguments.iter();
        let position = arguments.position(|argument| std::ptr::eq(&argument.value, self.item))?;
        Some((call, position))
    }

    pub fn block(self) -> Option<&'e TypedBlock> {
        match &self.form.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => Some(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.arm_body(matched),
            _ => None,
        }
    }

    fn arm_body(self, matched: &'e TypedMatch) -> Option<&'e TypedBlock> {
        let mut bodies = matched.arms.iter().map(|arm| &arm.body);
        bodies.find(|body| {
            body.expressions()
                .any(|expression| std::ptr::eq(expression, self.item))
        })
    }

    pub fn starts_a_statement(self) -> bool {
        match &self.form.kind {
            TypedExprKind::Control(_) | TypedExprKind::Fn(_) => true,
            TypedExprKind::Call(callee, _) => TypedLambda::inlinable_literal(callee).is_some(),
            _ => false,
        }
    }
}
