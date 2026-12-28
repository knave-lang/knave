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

    pub fn conflicts(&self) -> Diagnostics {
        (self.0.iter())
            .filter(|problem| problem.escaping.is_none())
            .map(|problem| problem.diagnostic.clone())
            .collect()
    }

    pub fn into_escapes(self) -> Diagnostics {
        (self.0.into_iter())
            .filter(|problem| problem.escaping.is_some())
            .map(|problem| problem.diagnostic)
            .collect()
    }
}
