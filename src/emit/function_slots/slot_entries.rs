use super::empty_let::EmptyLet;
use super::slot_entry::SlotEntry;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct SlotEntries {
    entries: Vec<SlotEntry>,
    empty_lets: Vec<EmptyLet>,
}

impl SlotEntries {
    pub(super) fn of(entry: SlotEntry) -> Self {
        Self {
            entries: vec![entry],
            empty_lets: Vec::new(),
        }
    }

    pub(super) fn of_empty_let(local: BindingId) -> Self {
        Self {
            entries: Vec::new(),
            empty_lets: vec![EmptyLet::of(local)],
        }
    }

    pub(super) fn absorb(&mut self, mut other: Self) {
        self.fill_empty_lets(other.first());
        other.fill_empty_lets(self.first());
        self.entries.extend(other.entries);
        self.empty_lets.extend(other.empty_lets);
    }

    fn fill_empty_lets(&mut self, entry: Option<SlotEntry>) {
        (self.empty_lets.iter_mut()).for_each(|empty| empty.receive(entry));
    }

    pub(super) fn first(&self) -> Option<SlotEntry> {
        self.entries.first().copied()
    }

    pub(super) fn all(&self) -> &[SlotEntry] {
        &self.entries
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn empty_lets(&self) -> &[EmptyLet] {
        &self.empty_lets
    }
}
