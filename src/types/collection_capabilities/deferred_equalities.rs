use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::unifier::DeferredEquality;

pub(in crate::types) trait DeferredEqualities {
    fn take_deferred_equalities(&mut self) -> Vec<DeferredEquality>;
    fn plain_mismatch(&mut self, expected: &Type, found: &Type, span: Span) -> Diagnostic;
}
