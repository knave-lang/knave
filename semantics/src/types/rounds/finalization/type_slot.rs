use crate::source::Span;

#[derive(Clone, Copy)]
pub(in crate::types) enum TypeSlot {
    Binder(Span),
    LiteralPattern(Span),
    Value,
    WrappedFunction,
}
