use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource, TypeReach};

pub(super) struct ClosureOrigin<'s> {
    slots: &'s SlotArena,
}

impl<'s> ClosureOrigin<'s> {
    pub(super) fn new(slots: &'s SlotArena) -> Self {
        Self { slots }
    }

    pub(super) fn takes_a_signature_at(&self, entry: &SlotEntry) -> bool {
        entry.reach != TypeReach::Assigned && self.is_written_at(entry)
    }

    pub(super) fn is_written_at(&self, entry: &SlotEntry) -> bool {
        let SlotSource::Slot(value) = entry.source else {
            return true;
        };
        (self.slots.get(value).place().holder()).is_none_or(|holder| {
            (self.slots.get(holder).entries().all().iter())
                .all(|entry| matches!(entry.source, SlotSource::Known(_)))
        })
    }
}
