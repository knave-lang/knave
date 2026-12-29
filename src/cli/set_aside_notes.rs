use super::broken_form::BrokenForm;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::EvaluationSurvey;

#[derive(Default)]
pub struct SetAsideNotes {
    noted: Vec<NotedForm>,
}

struct NotedForm {
    note: Diagnostic,
    failed_import: Option<Diagnostic>,
}

impl SetAsideNotes {
    pub fn add(&mut self, broken: &[BrokenForm], survey: &EvaluationSurvey) {
        self.noted.extend(broken.iter().map(|broken| {
            let is_import = survey.open_names().is_import(broken.form());
            NotedForm {
                note: broken.note(survey),
                failed_import: is_import.then(|| broken.error().clone()),
            }
        }));
    }

    pub fn hold_an_import(&self) -> bool {
        (self.noted.iter()).any(|noted| noted.failed_import.is_some())
    }

    pub fn all(&self) -> Diagnostics {
        self.noted.iter().map(|noted| noted.note.clone()).collect()
    }

    pub fn refusal_by_imports(&self) -> Diagnostics {
        let shown = |noted: &NotedForm| {
            let error = noted.failed_import.as_ref();
            error.unwrap_or(&noted.note).clone()
        };
        self.noted.iter().map(shown).collect()
    }
}
