use super::TypeChecker;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::discharge_rechecks::DischargeRechecks;
use crate::types::forms::KeyBorrowCheck;
use crate::types::ty::Type;
use crate::types::unifier::DeferredEquality;

impl DischargeRechecks for TypeChecker {
    fn take_deferred_equalities(&mut self) -> Vec<DeferredEquality> {
        self.unifier.take_deferred()
    }

    fn plain_mismatch(&mut self, expected: &Type, found: &Type, span: Span) -> Diagnostic {
        self.unification().plain_mismatch(expected, found, span)
    }

    fn recheck_key_borrows(&mut self) {
        for borrow in std::mem::take(&mut self.deferred.borrows.of_keys) {
            KeyBorrowCheck::new(self).check_undecided(&borrow);
        }
    }
}
