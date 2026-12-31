use super::argument_parts::ArgumentParts;
use crate::types::{Borrow, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub struct ReturnedArgument<'p> {
    argument: &'p TypedArgument,
    parts: ArgumentParts,
}

impl<'p> ReturnedArgument<'p> {
    pub fn new(argument: &'p TypedArgument, parts: ArgumentParts) -> Self {
        Self { argument, parts }
    }

    pub fn rest(self) -> Self {
        Self::new(self.argument, self.parts.rest())
    }

    pub fn lent_value(self) -> Option<&'p TypedExpr> {
        let is_lent =
            self.parts.include_the_argument_itself() && self.argument.borrow == Borrow::Shared;
        is_lent.then_some(&self.argument.value)
    }

    pub fn holder_of_contents(self) -> Option<&'p TypedExpr> {
        (self.parts.include_its_contents()).then_some(&self.argument.value)
    }
}
