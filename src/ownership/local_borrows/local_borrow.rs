use crate::core::{BindingId, FieldLabel};
use crate::ownership::dropped_value::DroppedValue;
use crate::source::Span;
use crate::types::TypedExpr;

pub(in crate::ownership) struct LocalBorrow<'e> {
    pub span: Span,
    pub dropped: DroppedValue,
    pub holders: Vec<BorrowHolder<'e>>,
    pub borrowed: &'e TypedExpr,
}

pub(in crate::ownership) struct DroppedBorrow<'e> {
    pub dropped: DroppedValue,
    pub(super) borrowed: &'e TypedExpr,
}

impl<'e> LocalBorrow<'e> {
    pub(super) fn new(span: Span, found: DroppedBorrow<'e>) -> Self {
        Self {
            span,
            dropped: found.dropped,
            holders: Vec::new(),
            borrowed: found.borrowed,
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
