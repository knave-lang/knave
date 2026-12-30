use super::broken_form::BrokenForm;
use crate::cli::error_location::{InputLocator, Location};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::SourceId;

#[derive(Default)]
pub struct RoundErrors {
    pub warnings: Diagnostics,
    pub entered: Diagnostics,
    pub broken: Vec<BrokenForm>,
}

impl RoundErrors {
    pub fn located(
        diagnostics: &Diagnostics,
        locator: &InputLocator,
        file_of: impl Fn(SourceId) -> String,
    ) -> Self {
        let mut errors = Self::default();
        for diagnostic in diagnostics.in_source_order() {
            if diagnostic.severity().is_error() {
                errors.add_error(diagnostic, locator.locate(diagnostic, &file_of));
            } else {
                errors.warnings.push(diagnostic.clone());
            }
        }
        errors
    }

    fn add_error(&mut self, error: &Diagnostic, location: Location) {
        match location {
            Location::Entered => self.entered.push(error.clone()),
            Location::Buffered(form) => self.broken.push(BrokenForm::new(form, error.clone())),
        }
    }
}
