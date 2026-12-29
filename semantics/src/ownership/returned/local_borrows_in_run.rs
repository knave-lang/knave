use super::local_borrow_in_run::{DroppedStorage, LocalBorrowInRun};
use crate::ownership::loans::LoanProblems;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct LocalBorrowsInRun<'p>(Vec<LocalBorrowInRun<'p>>);

impl<'p> LocalBorrowsInRun<'p> {
    pub fn extend(&mut self, found: Vec<LocalBorrowInRun<'p>>) {
        self.0.extend(found);
    }

    pub fn extend_with_escapes(&mut self, loans: &LoanProblems) {
        let escapes = loans.escapes().map(|(local, diagnostic)| LocalBorrowInRun {
            dropped: DroppedStorage::Local(local),
            diagnostic: diagnostic.clone(),
        });
        self.0.extend(escapes);
    }

    pub fn name_the_place(&self, value: &TypedExpr) -> bool {
        (value.place_root()).is_some_and(|root| {
            (self.0.iter()).any(
                |borrow| matches!(borrow.dropped, DroppedStorage::Local(local) if local == root),
            )
        })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'p> IntoIterator for LocalBorrowsInRun<'p> {
    type Item = LocalBorrowInRun<'p>;
    type IntoIter = std::vec::IntoIter<LocalBorrowInRun<'p>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
