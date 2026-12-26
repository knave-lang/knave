use super::use_kind::UseKind;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;

pub struct SitedUse {
    pub enclosing: BindingId,
    pub span: Span,
    pub kind: UseKind,
    pub passed: Option<Type>,
}
