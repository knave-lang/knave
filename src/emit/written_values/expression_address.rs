use std::ptr;

use crate::types::TypedExpr;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::emit) struct ExpressionAddress(*const TypedExpr);

impl ExpressionAddress {
    pub(in crate::emit) fn of(expression: &TypedExpr) -> Self {
        Self(ptr::from_ref(expression))
    }
}
