use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct WrittenProjection {
    pub(in crate::types) projection: BindingId,
    pub(in crate::types) owner: Type,
    pub(in crate::types) span: Span,
}
