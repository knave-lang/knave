use rustc_hash::FxHashSet;

use super::escaped_temporary::EscapedTemporary;
use super::labeled_spans::LabeledSpans;
use crate::ownership::problems::OwnershipProblems;
use crate::types::ReturnedTemporaryBorrows;

#[derive(Default)]
pub struct EscapedTemporaries(Vec<EscapedTemporary>);

impl EscapedTemporaries {
    pub fn unlabeled(self, labeled: &LabeledSpans) -> ReturnedTemporaryBorrows {
        let (every_call, some_calls): (Vec<_>, Vec<_>) = (self.0.into_iter())
            .filter(|escaped| !labeled.cover_any(&[escaped.value.span()]))
            .partition(|escaped| escaped.escapes_every_call);
        let mut reported_spans = FxHashSet::default();
        let mut reports = |temporaries: Vec<EscapedTemporary>| {
            (temporaries.into_iter())
                .map(|escaped| escaped.value)
                .filter(|dropped| reported_spans.insert(dropped.span()))
                .map(|dropped| OwnershipProblems::local_borrow(dropped.span(), &dropped))
                .collect()
        };
        ReturnedTemporaryBorrows {
            of_every_call: reports(every_call),
            of_some_calls: reports(some_calls),
        }
    }
}

impl Extend<EscapedTemporary> for EscapedTemporaries {
    fn extend<T: IntoIterator<Item = EscapedTemporary>>(&mut self, temporaries: T) {
        self.0.extend(temporaries);
    }
}
