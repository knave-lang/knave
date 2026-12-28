use super::refused_check::RefusedCheck;
use crate::diagnostic::Diagnostics;
use crate::ownership::{KeptValueReports, OwnershipErrors, PostponedErrors};

#[derive(Default)]
pub(super) struct CarriedErrors {
    kept_values: KeptValueReports,
    until_confirmed: PostponedErrors,
    until_kinds_are_emitted: PostponedErrors,
    of_the_latest_run: Diagnostics,
}

impl CarriedErrors {
    pub(super) fn is_empty(&self) -> bool {
        self.kept_values.is_empty()
            && self.until_confirmed.is_empty()
            && self.until_kinds_are_emitted.is_empty()
            && self.of_the_latest_run.is_empty()
    }

    pub(super) fn followed_by(self, later: OwnershipErrors) -> Self {
        Self {
            kept_values: self.kept_values.followed_by(later.kept_values),
            until_confirmed: self
                .until_confirmed
                .confirmed_by(later.postponed.until_confirmed),
            until_kinds_are_emitted: self
                .until_kinds_are_emitted
                .confirmed_by(later.postponed.until_kinds_are_emitted),
            of_the_latest_run: later.of_the_latest_run,
        }
    }

    pub(super) fn with_the_latest_run_replaced_by(self, refused: RefusedCheck) -> Diagnostics {
        self.kept_values
            .followed_by(refused.kept_values)
            .joined_to(self.until_confirmed.joined_to(refused.run.diagnostics))
    }

    pub(super) fn with_the_latest_run_added_to(self, mut found: Diagnostics) -> Diagnostics {
        found.extend(self.of_the_latest_run);
        let judged = self
            .until_confirmed
            .joined_to(self.until_kinds_are_emitted.joined_to(found));
        self.kept_values.joined_to(judged)
    }
}
