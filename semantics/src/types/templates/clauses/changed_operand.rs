use crate::source::Span;

#[derive(Clone, Copy)]
pub(in crate::types) struct ChangedOperand {
    pub(in crate::types) argument: usize,
    pub(in crate::types) change: OperandChange,
    pub(in crate::types) clause: Span,
}

#[derive(Clone, Copy)]
pub(in crate::types) enum OperandChange {
    Made,
    Dropped,
}
