use crate::source::Span;

#[derive(Clone, Copy)]
pub struct LetValue {
    pub binder_span: Span,
    pub annotated: bool,
}
