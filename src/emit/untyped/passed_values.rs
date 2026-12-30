use crate::types::{TypedArgument, TypedExpr};

pub(in crate::emit) trait PassedValues {
    fn count(&self) -> usize;
    fn value(&self, position: usize) -> &TypedExpr;
}

impl PassedValues for [TypedArgument] {
    fn count(&self) -> usize {
        self.len()
    }

    fn value(&self, position: usize) -> &TypedExpr {
        &self[position].value
    }
}

impl PassedValues for [&TypedExpr] {
    fn count(&self) -> usize {
        self.len()
    }

    fn value(&self, position: usize) -> &TypedExpr {
        self[position]
    }
}
