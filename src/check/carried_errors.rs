use super::held_refusals::HeldRefusals;
use super::refused_runs::RefusedRuns;
use super::refused_typing::RefusedTyping;
use crate::diagnostic::Diagnostics;
use crate::ownership::{KeptValueReports, OwnershipErrors, PostponedErrors};
use crate::types::TypedProgram;

#[derive(Default)]
pub(super) struct CarriedErrors {
    refusals: HeldRefusals,
    kept_values: KeptValueReports,
    until_confirmed: PostponedErrors,
    until_kinds_are_emitted: PostponedErrors,
    of_the_latest_run: Diagnostics,
}

impl CarriedErrors {
    pub(super) fn is_empty(&self) -> bool {
        self.refusals.is_empty()
            && self.kept_values.is_empty()
            && self.until_confirmed.is_empty()
            && self.until_kinds_are_emitted.is_empty()
            && self.of_the_latest_run.is_empty()
    }

    pub(super) fn followed_by(self, later: OwnershipErrors, program: &TypedProgram) -> Self {
        let refusals = self.refusals.judged_again(later.refusals, program);
        let kept_values = ((self.kept_values)
            .retaining_local_borrows(|borrow| refusals.include(borrow)))
        .followed_by(later.kept_values);
        Self {
            refusals,
            kept_values,
            until_confirmed: self
                .until_confirmed
                .confirmed_by(later.postponed.until_confirmed),
            until_kinds_are_emitted: self
                .until_kinds_are_emitted
                .confirmed_by(later.postponed.until_kinds_are_emitted),
            of_the_latest_run: later.of_the_latest_run,
        }
    }

    pub(super) fn with_the_latest_run_replaced_by(self, refused: RefusedTyping) -> RefusedRuns {
        let mut found = refused.run.diagnostics;
        let certain = self.refusals.into_certain_errors();
        if certain.is_empty() {
            let kept_values =
                (self.kept_values.without_local_borrows()).followed_by(refused.kept_values);
            return RefusedRuns::Typing(
                kept_values.joined_to(self.until_confirmed.joined_to(found)),
            );
        }
        found.retain(|diagnostic| !diagnostic.severity().is_error());
        found.extend(certain);
        RefusedRuns::Ownership(
            self.kept_values
                .joined_to(self.until_confirmed.joined_to(found)),
        )
    }

    pub(super) fn into_errors(self) -> Diagnostics {
        let mut found = self.refusals.into_errors();
        let is_refused = found.has_errors();
        found.extend(self.of_the_latest_run);
        if !is_refused {
            found = self.until_kinds_are_emitted.joined_to(found);
        }
        self.kept_values
            .joined_to(self.until_confirmed.joined_to(found))
    }
}
