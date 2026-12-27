use super::slot_entry::SlotEntry;
use crate::core::BindingId;

pub(super) struct EmptyLet {
    local: BindingId,
    first_entry: Option<SlotEntry>,
}

impl EmptyLet {
    pub(super) fn of(local: BindingId) -> Self {
        Self {
            local,
            first_entry: None,
        }
    }

    pub(super) fn receive(&mut self, entry: Option<SlotEntry>) {
        self.first_entry = self.first_entry.or(entry);
    }

    pub(super) fn local(&self) -> BindingId {
        self.local
    }

    pub(super) fn first_entry(&self) -> Option<SlotEntry> {
        self.first_entry
    }
}
