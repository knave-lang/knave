use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};

pub struct LoanProblem {
    diagnostic: Diagnostic,
    escaping: Option<BindingId>,
}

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

    fn is_an_outlived_borrow(&self) -> bool {
        self.diagnostic.code() == Some(&DiagnosticCode::OUTLIVED_VALUE)
    }
}

impl LoanProblems {
    pub fn one_per_place(found: impl IntoIterator<Item = LoanProblem>) -> Self {
        let mut reported_spans = FxHashSet::default();
        Self(
            found
                .into_iter()
                .filter(|problem| reported_spans.insert(problem.diagnostic.primary().span()))
                .collect(),
        )
    }

    pub fn escapes(&self) -> impl Iterator<Item = (BindingId, &Diagnostic)> {
        (self.0.iter()).filter_map(|problem| Some((problem.escaping?, &problem.diagnostic)))
    }

    pub fn sorted_into(self, conflicts: &mut Diagnostics, outlived: &mut Diagnostics) {
        for problem in self.0 {
            let found = if problem.is_an_outlived_borrow() {
                &mut *outlived
            } else {
                &mut *conflicts
            };
            found.extend(std::iter::once(problem.diagnostic).collect());
        }
    }
}
