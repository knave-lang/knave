use super::lending_types::LendingTypes;
use crate::types::{TypedArgument, TypedExpr, TypedProgram};

pub trait EmittedValue: Clone {
    fn expression(&self) -> &TypedExpr;

    fn with_expression(&self, expression: TypedExpr) -> Self;

    fn outlives_its_statement(&self) -> bool {
        true
    }

    fn lending_types(program: &TypedProgram) -> LendingTypes<'_> {
        LendingTypes::with_visible_borrows(program)
    }
}

impl EmittedValue for TypedExpr {
    fn expression(&self) -> &TypedExpr {
        self
    }

    fn with_expression(&self, expression: TypedExpr) -> Self {
        expression
    }
}

impl EmittedValue for TypedArgument {
    fn expression(&self) -> &TypedExpr {
        &self.value
    }

    fn with_expression(&self, expression: TypedExpr) -> Self {
        Self {
            value: expression,
            borrow: self.borrow,
        }
    }

    fn lending_types(program: &TypedProgram) -> LendingTypes<'_> {
        LendingTypes::with_opaque_borrows(program)
    }
}
