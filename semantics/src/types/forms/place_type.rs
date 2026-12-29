use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct PlaceType {
    pub(in crate::types) ty: Type,
    pub(in crate::types) span: Span,
}
