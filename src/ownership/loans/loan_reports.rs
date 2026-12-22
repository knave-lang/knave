use rustc_hash::FxHashSet;

use super::labeled_spans::LabeledSpans;
use crate::diagnostic::Diagnostic;

#[derive(Default)]
pub struct LoanReports {
    pub conflicts: Vec<Diagnostic>,
    pub dropped_values: Vec<Diagnostic>,
}

impl LoanReports {
    pub fn merged(mut self, other: Self) -> Self {
        self.conflicts.extend(other.conflicts);
        self.dropped_values.extend(other.dropped_values);
        self
    }

    pub fn reported_once(mut self) -> Self {
        Self::retain_first_at_each_span(&mut self.conflicts);
        Self::retain_first_at_each_span(&mut self.dropped_values);
        self
    }

    fn retain_first_at_each_span(diagnostics: &mut Vec<Diagnostic>) {
        let mut reported = FxHashSet::default();
        diagnostics.retain(|diagnostic| reported.insert(diagnostic.primary().span()));
    }

    pub fn unreported_dropped_values(self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        (self.dropped_values.into_iter())
            .filter(|diagnostic| !labeled.labels(diagnostic.primary().span()))
            .collect()
    }
}
