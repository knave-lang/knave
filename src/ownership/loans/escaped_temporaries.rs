use rustc_hash::FxHashSet;

use super::escaped_temporary::EscapedTemporary;
use super::labeled_spans::LabeledSpans;
use crate::ownership::problems::OwnershipProblems;
use crate::types::ReturnedTemporaryBorrows;

#[derive(Default)]
pub struct EscapedTemporaries(Vec<EscapedTemporary>);

impl EscapedTemporaries {
    pub fn unlabeled(self, labeled: &LabeledSpans) -> ReturnedTemporaryBorrows {
        let (moved, other): (Vec<_>, Vec<_>) = (self.0.into_iter())
            .filter(|escaped| !labeled.cover_any(&[escaped.value.span()]))
            .partition(|escaped| escaped.has_a_moved_part);
        let mut reported_spans = FxHashSet::default();
        let mut reports = |temporaries: Vec<EscapedTemporary>| {
            (temporaries.into_iter())
                .map(|escaped| escaped.value)
                .filter(|dropped| reported_spans.insert(dropped.span()))
                .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), &dropped))
                .collect()
        };
        ReturnedTemporaryBorrows {
            of_moved_parts: reports(moved),
            of_other_parts: reports(other),
        }
    }
}

impl Extend<EscapedTemporary> for EscapedTemporaries {
    fn extend<T: IntoIterator<Item = EscapedTemporary>>(&mut self, temporaries: T) {
        self.0.extend(temporaries);
    }
}
