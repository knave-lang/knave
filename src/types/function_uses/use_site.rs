use super::sited_use::SitedUse;
use super::use_kind::UseKind;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct UseSite {
    pub(in crate::types) enclosing: BindingId,
    pub(in crate::types) span: Span,
    pub(in crate::types) actual: Type,
    pub(in crate::types) kind: UseKind,
}

impl UseSite {
    pub(super) fn passing<Used>(&self, passed: Option<Used>) -> SitedUse<Used> {
        SitedUse {
            enclosing: self.enclosing,
            span: self.span,
            kind: self.kind,
            passed,
        }
    }
}
