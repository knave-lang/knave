use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct LoweredAssociatedValue {
    pub projection: BindingId,
    pub value: Type,
    pub span: Span,
}
