use super::slot_entry::SlotEntry;
use crate::core::BindingId;

pub(super) struct EmptyLet {
    pub(super) local: BindingId,
    pub(super) first_entry: Option<SlotEntry>,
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
}
