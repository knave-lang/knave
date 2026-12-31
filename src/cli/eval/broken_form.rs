use rustc_hash::FxHashSet;

use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::{EvaluationSurvey, ReachNode, SetAsideProblems};
use crate::source::Span;

pub struct BrokenForm {
    form: Span,
    error: Diagnostic,
}

impl BrokenForm {
    pub fn new(form: Span, error: Diagnostic) -> Self {
        Self { form, error }
    }

    pub fn form(&self) -> Span {
        self.form
    }

    pub fn reach_node(&self, survey: &EvaluationSurvey) -> ReachNode {
        let form = ReachNode::Form(self.form);
        if self
            .error
            .labels()
            .any(|label| self.form.contains(label.span()))
        {
            return form;
        }
        let library = survey.library_of(self.error.primary().span());
        library.unwrap_or(form)
    }

    pub fn error(&self) -> &Diagnostic {
        &self.error
    }

    pub fn notes(broken: &[Self], survey: &EvaluationSurvey) -> Diagnostics {
        broken.iter().map(|broken| broken.note(survey)).collect()
    }

    pub fn note(&self, survey: &EvaluationSurvey) -> Diagnostic {
        let bound = survey.names_bound_by(self.form);
        let mut seen = FxHashSet::default();
        let names: Vec<&str> = bound
            .iter()
            .map(|name| &*name.name)
            .filter(|name| seen.insert(*name))
            .collect();
        SetAsideProblems::set_aside_by_eval(&names, self.form, &self.error)
    }
}
