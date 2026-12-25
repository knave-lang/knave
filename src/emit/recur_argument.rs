use super::emitted_value::EmittedValue;
use crate::types::{TypedArgument, TypedExpr};

#[derive(Clone)]
pub struct RecurArgument {
    argument: TypedArgument,
}

impl RecurArgument {
    pub fn new(argument: &TypedArgument) -> Self {
        Self {
            argument: argument.clone(),
        }
    }

    pub fn argument(&self) -> &TypedArgument {
        &self.argument
    }
}

impl EmittedValue for RecurArgument {
    fn expression(&self) -> &TypedExpr {
        &self.argument.value
    }

    fn with_expression(&self, expression: TypedExpr) -> Self {
        Self {
            argument: self.argument.with_expression(expression),
        }
    }

    fn outlives_its_statement(&self) -> bool {
        false
    }
}
