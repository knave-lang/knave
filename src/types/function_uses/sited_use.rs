use super::named_use::NamedUse;
use super::use_kind::UseKind;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;

pub struct SitedUse {
    pub enclosing: BindingId,
    pub span: Span,
    pub named_at: Span,
    pub kind: UseKind,
    pub passed: Option<Type>,
}

impl SitedUse {
    pub(in crate::types) fn naming(&self, used: BindingId) -> NamedUse {
        NamedUse {
            used: Some(used),
            named_at: self.named_at,
            enclosing: self.enclosing,
            call: self.span,
        }
    }
}
