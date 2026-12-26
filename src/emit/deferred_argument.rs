use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use crate::types::{TypedArgument, TypedExpr};

#[derive(Clone)]
pub struct DeferredArgument<'e> {
    argument: Cow<'e, TypedArgument>,
}

impl<'e> DeferredArgument<'e> {
    pub fn new(argument: &'e TypedArgument) -> Self {
        Self {
            argument: Cow::Borrowed(argument),
        }
    }

    pub fn into_argument(self) -> Cow<'e, TypedArgument> {
        self.argument
    }
}

impl EmittedValue for DeferredArgument<'_> {
    fn expression(&self) -> &TypedExpr {
        &self.argument.value
    }

    fn with_expression(&self, expression: TypedExpr) -> Self {
        Self {
            argument: Cow::Owned(self.argument.with_expression(expression)),
        }
    }

    fn outlives_its_statement(&self) -> bool {
        false
    }

    fn is_deferred(&self) -> bool {
        true
    }
}
