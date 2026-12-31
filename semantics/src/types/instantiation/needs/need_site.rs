use crate::scope::Scope;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct NeedSite {
    pub(in crate::types::instantiation) call: Span,
    pub(in crate::types::instantiation) passing_expansion: Option<Scope>,
}
