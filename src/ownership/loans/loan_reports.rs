use rustc_hash::FxHashSet;

use super::labeled_spans::LabeledSpans;
use crate::diagnostic::{Diagnostic, Label};
use crate::ownership::lambda_address::LambdaAddress;
use crate::source::Span;

#[derive(Default)]
pub struct LoanReports {
    pub conflicts: Vec<Diagnostic>,
    pub dropped_values: Vec<DroppedValueReport>,
    pub field_passers: FxHashSet<LambdaAddress>,
}

pub struct DroppedValueReport {
    pub diagnostic: Diagnostic,
    pub built_at: Option<Span>,
}

impl From<Diagnostic> for DroppedValueReport {
    fn from(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostic,
            built_at: None,
        }
    }
}

impl DroppedValueReport {
    fn is_explained_by(&self, labeled: &LabeledSpans) -> bool {
        let mut spans: Vec<Span> = self.diagnostic.labels().map(Label::span).collect();
        spans.extend(self.built_at);
        labeled.cover_any(&spans)
    }
}

impl LoanReports {
    pub fn merged(mut self, other: Self) -> Self {
        self.conflicts.extend(other.conflicts);
        self.dropped_values.extend(other.dropped_values);
        self.field_passers.extend(other.field_passers);
        self
    }

    pub fn reported_once(mut self) -> Self {
        let mut conflicts = FxHashSet::default();
        (self.conflicts).retain(|conflict| conflicts.insert(conflict.primary().span()));
        let mut dropped = FxHashSet::default();
        (self.dropped_values).retain(|report| dropped.insert(report.diagnostic.primary().span()));
        self
    }

    pub fn unreported_dropped_values(self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        (self.dropped_values.into_iter())
            .filter(|report| !report.is_explained_by(labeled))
            .map(|report| report.diagnostic)
            .collect()
    }
}
