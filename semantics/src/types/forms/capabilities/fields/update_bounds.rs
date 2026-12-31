use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) trait UpdateBounds {
    fn unbound_update(&self, owner: &Type, span: Span) -> Diagnostic;
}
