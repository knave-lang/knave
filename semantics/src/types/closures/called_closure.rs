use crate::core::ClosureKind;
use crate::types::{TypedBodyItem, TypedLambda};

pub struct CalledClosure<'l> {
    lambda: &'l TypedLambda,
    arguments: usize,
}

impl<'l> CalledClosure<'l> {
    pub fn new(lambda: &'l TypedLambda, arguments: usize) -> Self {
        Self { lambda, arguments }
    }

    pub fn is_inlined(&self) -> bool {
        self.lambda.kind == ClosureKind::Fn
            && self.lambda.facts.moved_captures.is_empty()
            && self.lambda.wraps.is_none()
            && !self.lambda.body.contains_try()
            && matches!(self.lambda.body.items.as_slice(), [TypedBodyItem::Expr(_)])
            && self.lambda.params.len() == self.arguments
    }
}
