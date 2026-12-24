use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) enum TypeSlot {
    Binder(Span),
    LiteralPattern(Span),
    Value,
    WrappedFunction,
}
