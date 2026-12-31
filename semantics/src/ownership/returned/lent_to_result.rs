use crate::ownership::dropped_value::DroppedValue;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct LentToResult {
    pub borrow: Span,
    pub dropped: DroppedValue,
}

impl LentToResult {
    pub fn new(borrow: &TypedExpr, dropped: DroppedValue) -> Self {
        Self {
            borrow: borrow.span,
            dropped,
        }
    }

    pub fn temporary(built: &TypedExpr) -> Self {
        Self::new(built, DroppedValue::Temporary(built.span))
    }
}
