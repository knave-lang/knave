use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) struct ClausePlaceholder {
    pub(super) argument: usize,
    pub(super) clause: Span,
}
