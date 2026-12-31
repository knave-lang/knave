use super::ty::Type;
use super::unification::DeferredEquality;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) trait DischargeRechecks {
    fn take_deferred_equalities(&mut self) -> Vec<DeferredEquality>;
    fn plain_mismatch(&mut self, expected: &Type, found: &Type, span: Span) -> Diagnostic;
    fn recheck_key_borrows(&mut self);
}
