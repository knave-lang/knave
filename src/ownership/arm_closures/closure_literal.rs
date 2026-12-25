use std::ptr;

use super::literal_capture::LiteralCapture;
use crate::source::Span;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct ClosureLiteral<'p> {
    closure: &'p TypedExpr,
    capture: LiteralCapture,
}

impl<'p> ClosureLiteral<'p> {
    pub fn new(closure: &'p TypedExpr, capture: LiteralCapture) -> Self {
        Self { closure, capture }
    }

    pub fn closure(&self) -> &'p TypedExpr {
        self.closure
    }

    pub fn capture(&self) -> LiteralCapture {
        self.capture
    }

    pub fn span(&self) -> Span {
        self.closure.span
    }

    pub fn is_same_closure(&self, other: &Self) -> bool {
        ptr::eq(self.closure, other.closure)
    }
}
