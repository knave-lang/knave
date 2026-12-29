use crate::source::Span;

pub enum OwnershipCause {
    Use(Span),
    Declaration(Span),
    NewValue(Span),
}
