use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct ReopenedPosition {
    pub(in crate::types) variable: Type,
    pub(in crate::types) pinned: Type,
    pub(in crate::types) span: Span,
}
