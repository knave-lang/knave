use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};

pub struct LoanProblem {
    diagnostic: Diagnostic,
    escaping: Option<BindingId>,
}

#[derive(Default)]
pub struct LoanProblems(Vec<LoanProblem>);

impl LoanProblem {
    pub fn conflict(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostic,
            escaping: None,
        }
    }

    pub fn escape_of(local: BindingId, diagnostic: Diagnostic) -> Self {
        Self {
            diagnostic,
            escaping: Some(local),
        }
    }
}

impl LoanProblems {
    pub fn one_per_place(mut self) -> Self {
        let mut reported_spans = FxHashSet::default();
        (self.0).retain(|problem| reported_spans.insert(problem.diagnostic.primary().span()));
        self
    }

    pub fn escapes(&self) -> impl Iterator<Item = (BindingId, &Diagnostic)> {
        (self.0.iter()).filter_map(|problem| Some((problem.escaping?, &problem.diagnostic)))
    }

    pub fn into_diagnostics(self) -> Diagnostics {
        self.0
            .into_iter()
            .map(|problem| problem.diagnostic)
            .collect()
    }
}

impl Extend<LoanProblem> for LoanProblems {
    fn extend<T: IntoIterator<Item = LoanProblem>>(&mut self, problems: T) {
        self.0.extend(problems);
    }
}
