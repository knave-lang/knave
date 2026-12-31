use crate::source::Span;
use crate::types::ty::Type;

#[derive(PartialEq)]
pub struct DeferredEquality {
    pub projected: Type,
    pub other: Type,
    pub span: Span,
}
