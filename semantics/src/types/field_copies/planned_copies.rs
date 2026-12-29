use super::copy_key::CopyKey;
use super::planned_copy::PlannedCopy;
use crate::core::BindingId;

#[derive(Default)]
pub(in crate::types) struct PlannedCopies {
    copies: Vec<PlannedCopy>,
}

impl PlannedCopies {
    pub(super) fn new(copies: Vec<PlannedCopy>) -> Self {
        Self { copies }
    }

    pub(in crate::types) fn is_empty(&self) -> bool {
        self.copies.is_empty()
    }

    pub(super) fn of(&self, reader: BindingId) -> impl Iterator<Item = &PlannedCopy> {
        (self.copies.iter()).filter(move |copy| copy.key().reader() == reader)
    }

    pub(super) fn get(&self, key: &CopyKey) -> Option<&PlannedCopy> {
        self.copies.iter().find(|copy| copy.key() == key)
    }

    pub(super) fn completed(mut self, known: &Self) -> Self {
        let missing: Vec<PlannedCopy> = (known.copies.iter())
            .filter(|copy| self.get(copy.key()).is_none())
            .cloned()
            .collect();
        self.copies.extend(missing);
        self
    }
}
