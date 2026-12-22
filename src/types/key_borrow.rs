use super::ty::Type;
use crate::source::Span;

pub(super) struct KeyBorrow {
    pub(super) key: Type,
    pub(super) query: Type,
    pub(super) span: Span,
}
