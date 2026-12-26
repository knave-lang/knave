use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};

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
}

impl LoanProblems {
    pub fn one_per_place(found: impl Iterator<Item = LoanProblem>) -> Self {
        let mut reported_spans = FxHashSet::default();
        Self(
            found
                .filter(|problem| reported_spans.insert(problem.diagnostic.primary().span()))
                .collect(),
        )
    }

    pub fn escaping_locals(&self) -> FxHashSet<BindingId> {
        self.0
            .iter()
            .filter_map(|problem| problem.escaping)
            .collect()
    }

    pub fn into_diagnostics(self) -> Diagnostics {
        self.0
            .into_iter()
            .map(|problem| problem.diagnostic)
            .collect()
    }
}
