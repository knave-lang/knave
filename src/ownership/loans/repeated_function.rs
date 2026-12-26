use super::next_pass::NextPass;
use crate::core::BindingId;
use crate::types::{TailCalls, TypedArgument, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct RepeatedFunction<'w> {
    function: BindingId,
    lambda: &'w TypedLambda,
}

impl<'w> RepeatedFunction<'w> {
    pub fn of(function: BindingId, lambda: &'w TypedLambda) -> Self {
        Self { function, lambda }
    }

    pub fn next_pass(
        &self,
        callee: &TypedExpr,
        arguments: &'w [TypedArgument],
    ) -> Option<NextPass<'w>> {
        (self.is(callee) && self.repeats_with(arguments))
            .then(|| NextPass::new(&self.lambda.params, arguments))
    }

    fn is(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(called, _)) if called == self.function)
    }

    fn repeats_with(&self, arguments: &[TypedArgument]) -> bool {
        (TailCalls::of(Some(self.function), self.lambda)
            .arguments()
            .iter())
        .any(|passed| std::ptr::eq(*passed, arguments))
    }
}
