use crate::core::BindingId;
use crate::source::Span;

pub(in crate::types) trait CopyDemands {
    fn copied_again_at(&self, binding: BindingId) -> Option<Span>;
}
