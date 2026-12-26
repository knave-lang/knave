use super::refused_check::RefusedCheck;
use crate::diagnostic::Diagnostics;
use crate::ownership::{KeptValueReports, OwnershipErrors, PostponedErrors};

#[derive(Default)]
pub(super) struct CarriedErrors {
    kept_values: KeptValueReports,
    postponed: PostponedErrors,
    of_the_latest_run: Diagnostics,
}

impl CarriedErrors {
    pub(super) fn is_empty(&self) -> bool {
        self.kept_values.is_empty()
            && self.postponed.is_empty()
            && self.of_the_latest_run.is_empty()
    }

    pub(super) fn followed_by(self, later: OwnershipErrors) -> Self {
        Self {
            kept_values: self.kept_values.followed_by(later.kept_values),
            postponed: self.postponed.confirmed_by(later.postponed),
            of_the_latest_run: later.of_the_latest_run,
        }
    }

    pub(super) fn with_the_latest_run_replaced_by(self, refused: RefusedCheck) -> Diagnostics {
        self.kept_values
            .followed_by(refused.kept_values)
            .joined_to(self.postponed.joined_to(refused.run.diagnostics))
    }

    pub(super) fn with_the_latest_run_added_to(self, mut found: Diagnostics) -> Diagnostics {
        found.extend(self.of_the_latest_run);
        self.kept_values.joined_to(self.postponed.joined_to(found))
    }
}
