use crate::source::Span;

pub(super) struct UnreachableArm {
    pub position: usize,
    pub pattern: Span,
    pub covered_by: Option<Span>,
}
