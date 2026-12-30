use crate::source::Span;

pub enum OwnershipCause {
    Use(Span),
    LentUse(Span),
    Declaration(Span),
    NewValue(Span),
}
