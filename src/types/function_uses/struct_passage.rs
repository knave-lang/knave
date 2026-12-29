use crate::core::BindingId;
use crate::scope::Scope;
use crate::source::Span;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructPassage {
    pub(in crate::types) enclosing: BindingId,
    pub(in crate::types) call: Span,
    pub(in crate::types) passing_expansion: Option<Scope>,
}
