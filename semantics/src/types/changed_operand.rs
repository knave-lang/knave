use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) struct ChangedOperand {
    pub(super) argument: usize,
    pub(super) change: OperandChange,
    pub(super) clause: Span,
}

#[derive(Clone, Copy)]
pub(super) enum OperandChange {
    Made,
    Dropped,
}
