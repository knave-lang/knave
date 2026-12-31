use crate::core::BindingId;
use crate::source::Span;

pub(in crate::types) struct WrittenDerive {
    pub(in crate::types) span: Span,
    pub(in crate::types) traits: Vec<(BindingId, Span)>,
}
