use crate::scope::Scope;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) struct NeedSite {
    pub(super) call: Span,
    pub(super) passing_expansion: Option<Scope>,
}
