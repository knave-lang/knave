use crate::core::{BindingId, FieldLabel};
use crate::ownership::dropped_value::DroppedValue;
use crate::source::Span;
use crate::types::TypedExpr;

pub(in crate::ownership) struct LocalBorrow<'e> {
    pub span: Span,
    pub borrow: DroppedBorrow<'e>,
    pub holders: Vec<BorrowHolder<'e>>,
}

pub(in crate::ownership) struct DroppedBorrow<'e> {
    pub dropped: DroppedValue,
    pub borrowed: &'e TypedExpr,
}

impl<'e> LocalBorrow<'e> {
    pub(super) fn new(span: Span, borrow: DroppedBorrow<'e>) -> Self {
        Self {
            span,
            borrow,
            holders: Vec::new(),
        }
    }

    pub(super) fn held_by(mut self, holder: BorrowHolder<'e>) -> Self {
        self.holders.push(holder);
        self
    }
}

pub(in crate::ownership) enum BorrowHolder<'e> {
    Field(BindingId, &'e FieldLabel),
    Payload(BindingId, usize),
}
