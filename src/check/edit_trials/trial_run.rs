use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Clone)]
pub(super) struct TrialRun {
    left: Diagnostics,
    adds_an_error: bool,
}

impl TrialRun {
    pub(super) fn of(mut left: Diagnostics, before: &Diagnostics) -> Self {
        left.retain(|diagnostic| diagnostic.severity().is_error());
        let adds_an_error = !(&left).into_iter().all(|error| Self::hold(before, error));
        Self {
            left,
            adds_an_error,
        }
    }

    pub(super) fn fixes(&self, error: &Diagnostic) -> bool {
        !self.adds_an_error && !Self::hold(&self.left, error)
    }

    fn hold(errors: &Diagnostics, error: &Diagnostic) -> bool {
        (errors.into_iter()).any(|known| known.reports_the_error_of(error))
    }
}
