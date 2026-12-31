use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct OpenWrite {
    pub(in crate::types) collection: Type,
    pub(in crate::types) key: Type,
    pub(in crate::types) item: Type,
    pub(in crate::types) span: Span,
}
