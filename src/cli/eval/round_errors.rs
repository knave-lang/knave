use rustc_hash::FxHashSet;

use super::broken_form::BrokenForm;
use crate::cli::error_location::{InputLocator, Location};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::EvaluationSurvey;
use crate::source::{SourceId, Span};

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

    pub fn refusal_by_hidden_names(&self, survey: &EvaluationSurvey) -> Option<Diagnostics> {
        let hides_names = |error: &Diagnostic| {
            survey
                .uses()
                .hide_names_by_error_at(InputLocator::place_of(error))
        };
        let failed = self.forms_with(hides_names);
        let (hiding, others): (Vec<&BrokenForm>, Vec<&BrokenForm>) =
            (self.broken.iter()).partition(|broken| failed.contains(&broken.form()));
        let mut refusal = self.entered.clone();
        refusal.retain(hides_names);
        refusal.extend(hiding.iter().map(|broken| broken.error().clone()).collect());
        if refusal.is_empty() {
            return None;
        }
        refusal.extend(others.iter().map(|broken| broken.note(survey)).collect());
        Some(refusal)
    }

    fn forms_with(&self, is_sought: impl Fn(&Diagnostic) -> bool) -> FxHashSet<Span> {
        let holders = self.broken.iter();
        let holders = holders.filter(|broken| is_sought(broken.error()));
        holders.map(BrokenForm::form).collect()
    }

    fn add_error(&mut self, error: &Diagnostic, location: Location) {
        match location {
            Location::Entered => self.entered.push(error.clone()),
            Location::Buffered(form) => self.broken.push(BrokenForm::new(form, error.clone())),
        }
    }
}
