use rustc_hash::FxHashSet;

use super::labeled_spans::LabeledSpans;
use crate::diagnostic::Diagnostic;
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::problems::OwnershipProblems;

#[derive(Default)]
pub struct EscapedTemporaries(Vec<DroppedValue>);

impl EscapedTemporaries {
    pub fn unlabeled(self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let mut reported_spans = FxHashSet::default();
        self.0
            .iter()
            .filter(|dropped| !labeled.cover_any(&[dropped.span()]))
            .filter(|dropped| reported_spans.insert(dropped.span()))
            .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), dropped))
            .collect()
    }
}

impl Extend<DroppedValue> for EscapedTemporaries {
    fn extend<T: IntoIterator<Item = DroppedValue>>(&mut self, dropped: T) {
        self.0.extend(dropped);
    }
}
