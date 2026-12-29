use super::sited_use::SitedUse;
use super::use_kind::UseKind;
use crate::core::BindingId;
use crate::scope::Scope;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct UseSite {
    pub(in crate::types) enclosing: BindingId,
    pub(in crate::types) span: Span,
    pub(in crate::types) passing_expansion: Option<Scope>,
    pub(in crate::types) actual: Type,
    pub(in crate::types) kind: UseKind,
}

impl UseSite {
    pub(super) fn passing(&self, passed: Option<Type>) -> SitedUse {
        SitedUse {
            enclosing: self.enclosing,
            span: self.span,
            passing_expansion: self.passing_expansion,
            kind: self.kind,
            passed,
        }
    }
}
