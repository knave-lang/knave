use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::unification::DeferredEquality;

pub(in crate::types) trait DischargeRechecks {
    fn take_deferred_equalities(&mut self) -> Vec<DeferredEquality>;
    fn plain_mismatch(&mut self, expected: &Type, found: &Type, span: Span) -> Diagnostic;
    fn recheck_key_borrows(&mut self);
}
