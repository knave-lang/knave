use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;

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

    fn place(&self) -> Span {
        self.diagnostic.primary().span()
    }
}

impl LoanProblems {
    pub fn one_per_place(found: impl IntoIterator<Item = LoanProblem>) -> Self {
        let mut reported_spans = FxHashSet::default();
        Self(
            found
                .into_iter()
                .filter(|problem| reported_spans.insert(problem.place()))
                .collect(),
        )
    }

    pub fn apart_from(mut self, others: &Self) -> Self {
        let reported: FxHashSet<Span> = others.0.iter().map(LoanProblem::place).collect();
        (self.0).retain(|problem| !reported.contains(&problem.place()));
        self
    }

    pub fn following(self, earlier: Vec<Diagnostic>) -> Diagnostics {
        let mut diagnostics: Diagnostics = earlier.into_iter().collect();
        diagnostics.extend(self.into_diagnostics());
        diagnostics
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
