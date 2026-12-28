use rustc_hash::FxHashSet;

use super::known_source::KnownSource;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::ownership::postponed_reports::PostponedReports;

enum LoanProblemKind {
    Standing,
    UntilConfirmed,
    UntilKindsAreEmitted,
    EscapeOf(BindingId),
}

pub struct LoanProblem {
    diagnostic: Diagnostic,
    kind: LoanProblemKind,
}

pub struct LoanProblems(Vec<LoanProblem>);

impl LoanProblem {
    pub fn conflict(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostic,
            kind: LoanProblemKind::Standing,
        }
    }

    pub fn over_closures_from(source: KnownSource, diagnostic: Diagnostic) -> Self {
        let kind = match source {
            KnownSource::Written => LoanProblemKind::UntilConfirmed,
            KnownSource::Returned => LoanProblemKind::UntilKindsAreEmitted,
        };
        Self { diagnostic, kind }
    }

    pub fn escape_of(local: BindingId, diagnostic: Diagnostic) -> Self {
        Self {
            diagnostic,
            kind: LoanProblemKind::EscapeOf(local),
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
        (self.0.iter()).filter_map(|problem| match problem.kind {
            LoanProblemKind::EscapeOf(local) => Some((local, &problem.diagnostic)),
            _ => None,
        })
    }

    pub fn add_to(self, standing: &mut Diagnostics, postponed: &mut PostponedReports) {
        for problem in self.0 {
            let reports = match problem.kind {
                LoanProblemKind::Standing | LoanProblemKind::EscapeOf(_) => &mut *standing,
                LoanProblemKind::UntilConfirmed => &mut postponed.until_confirmed,
                LoanProblemKind::UntilKindsAreEmitted => &mut postponed.until_kinds_are_emitted,
            };
            reports.extend(problem.diagnostic.into());
        }
    }
}
