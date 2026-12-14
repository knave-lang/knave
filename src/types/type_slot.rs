use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) enum TypeSlot {
    Binder(Span),
    Value,
    WrappedFunction,
}
