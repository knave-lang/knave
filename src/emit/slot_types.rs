use super::function_slot::FunctionSlot;
use super::held_types::HeldTypes;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource, TypeReach};
use super::written_sites::WrittenSites;

pub(super) struct SlotTypes<'s> {
    slots: &'s SlotArena,
    sites: WrittenSites,
}

impl<'s> SlotTypes<'s> {
    pub(super) fn written_for(slots: &'s SlotArena) -> WrittenSites {
        let mut types = Self {
            slots,
            sites: WrittenSites::default(),
        };
        while types.writes_another() {}
        types.sites
    }

    fn writes_another(&mut self) -> bool {
        let written = self.sites.count();
        for (slot, unsettled) in self.unsettled_entries() {
            self.write(slot, &unsettled);
        }
        self.sites.count() > written
    }

    fn unsettled_entries(&self) -> Vec<(&'s FunctionSlot, Vec<&'s SlotEntry>)> {
        let held = HeldTypes::of(self.slots, &self.sites);
        (self.slots.all())
            .filter(|(id, slot)| !slot.takes_any && held.needs_type(*id))
            .map(|(_, slot)| {
                let entries = slot.entries.iter();
                (
                    slot,
                    entries.filter(|entry| !held.is_settled(entry)).collect(),
                )
            })
            .collect()
    }

    fn write(&mut self, slot: &FunctionSlot, unsettled: &[&SlotEntry]) {
        if !unsettled.is_empty() {
            self.sites.add_lets(slot.empty_lets.iter().copied());
        }
        for entry in unsettled {
            self.write_entry(entry);
        }
    }

    fn write_entry(&mut self, entry: &SlotEntry) {
        match (entry.reach, entry.source) {
            (TypeReach::Let(local), _) => self.sites.add_lets([local]),
            (TypeReach::Open, SlotSource::Slot(value)) => {
                self.sites
                    .add_value(self.slots.get(value).written_at.clone());
            }
            _ => {}
        }
    }
}
