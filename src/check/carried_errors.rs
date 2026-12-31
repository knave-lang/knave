use super::held_refusals::HeldRefusals;
use super::refused_runs::RefusedRuns;
use super::refused_typing::RefusedTyping;
use crate::diagnostic::Diagnostics;
use crate::ownership::{KeptValueReports, OwnershipErrors, PostponedErrors, RefusedCalls};
use crate::types::TypedProgram;

#[derive(Default)]
pub(super) struct CarriedErrors {
    refusals: HeldRefusals,
    kept_values: KeptValueReports,
    postponed: PostponedErrors,
    refused_calls: RefusedCalls,
    of_the_latest_run: Diagnostics,
}

impl CarriedErrors {
    pub(super) fn is_empty(&self) -> bool {
        self.refusals.is_empty()
            && self.kept_values.is_empty()
            && self.postponed.is_empty()
            && self.of_the_latest_run.is_empty()
    }

    pub(super) fn followed_by(mut self, later: OwnershipErrors, program: &TypedProgram) -> Self {
        let refusals = self.refusals.judged_again(later.refusals, program);
        let kept_values = ((self.kept_values)
            .retaining_local_borrows(|borrow| refusals.include(borrow)))
        .followed_by(later.kept_values);
        self.refused_calls.extend(later.refused_calls);
        Self {
            refusals,
            kept_values,
            postponed: self.postponed.confirmed_by(later.postponed),
            refused_calls: self.refused_calls,
            of_the_latest_run: later.of_the_latest_run,
        }
    }

    pub(super) fn with_the_latest_run_replaced_by(self, refused: RefusedTyping) -> RefusedRuns {
        let mut found = refused.run.diagnostics;
        let certain = self.refusals.into_certain_errors();
        if certain.is_empty() {
            let kept_values =
                (self.kept_values.without_local_borrows()).followed_by(refused.kept_values);
            let found = kept_values.joined_to(self.postponed.joined_to(found));
            return RefusedRuns::Typing(self.refused_calls.with_one_error_each(found));
        }
        found.retain(|diagnostic| !diagnostic.severity().is_error());
        found.extend(certain);
        let found = self.kept_values.joined_to(self.postponed.joined_to(found));
        RefusedRuns::Ownership(self.refused_calls.with_one_error_each(found))
    }

    pub(super) fn into_errors(self) -> Diagnostics {
        let mut found = self.refusals.into_errors();
        found.extend(self.of_the_latest_run);
        let found = self.kept_values.joined_to(self.postponed.joined_to(found));
        self.refused_calls.with_one_error_each(found)
    }
}
