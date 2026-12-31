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
                .hidden_names()
                .are_hidden_by_error_at(InputLocator::place_of(error))
        };
        let mut entered = self.entered.clone();
        entered.retain(hides_names);
        let failed = self.forms_with(hides_names);
        if !entered.is_empty() || !failed.is_empty() {
            let is_blamed = |broken: &BrokenForm| failed.contains(&broken.form());
            return Some(self.refusal(entered, is_blamed, survey));
        }
        let causes = survey.hidden_names().causes_in(survey.reach())?;
        let is_blamed = |broken: &BrokenForm| causes.contains(&broken.reach_node(survey));
        Some(self.refusal(entered, is_blamed, survey))
    }

    fn refusal(
        &self,
        entered: Diagnostics,
        is_blamed: impl Fn(&BrokenForm) -> bool,
        survey: &EvaluationSurvey,
    ) -> Diagnostics {
        let (blamed, others): (Vec<&BrokenForm>, Vec<&BrokenForm>) =
            (self.broken.iter()).partition(|broken| is_blamed(broken));
        let mut refusal = entered;
        refusal.extend(blamed.iter().map(|broken| broken.error().clone()).collect());
        refusal.extend(others.iter().map(|broken| broken.note(survey)).collect());
        refusal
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
