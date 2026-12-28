use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct NamedUse {
    pub(in crate::types) used: Option<BindingId>,
    pub(in crate::types) named_at: Span,
    pub(in crate::types) enclosing: BindingId,
    pub(in crate::types) call: Span,
}
