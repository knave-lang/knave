use super::function_slot::FunctionSlot;
use super::function_sources::FunctionSources;
use super::held_types::HeldTypes;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource};
use super::untyped_entries::UntypedEntries;
use super::written_sites::WrittenSites;
use crate::core::BindingId;

pub(super) struct SlotTypes<'s> {
    slots: &'s SlotArena,
    sites: WrittenSites,
}

impl<'s> SlotTypes<'s> {
    pub(super) fn written_for(slots: &'s SlotArena) -> WrittenSites {
        Self::settled(slots).sites
    }

    pub(super) fn shared_results(slots: &'s SlotArena) -> Vec<BindingId> {
        let types = Self::settled(slots);
        HeldTypes::of(slots, &types.sites).shared_results()
    }

    fn settled(slots: &'s SlotArena) -> Self {
        let mut types = Self {
            slots,
            sites: WrittenSites::default(),
        };
        while types.writes_another() {}
        types
    }

    fn writes_another(&mut self) -> bool {
        let written = self.sites.count();
        self.sites.extend(self.needed_sites());
        self.sites.count() > written
    }

    fn needed_sites(&self) -> WrittenSites {
        let held = HeldTypes::of(self.slots, &self.sites);
        let mut sites = WrittenSites::default();
        for (_, slot) in (self.slots.all()).filter(|(id, _)| held.needs_type(*id)) {
            sites.extend(self.sites_for(slot, &held));
        }
        sites
    }

    fn sites_for(&self, slot: &FunctionSlot, held: &HeldTypes) -> WrittenSites {
        let mut sites = WrittenSites::default();
        let untyped = UntypedEntries::new(self.slots, held);
        let empty_lets = (slot.empty_lets.iter())
            .filter(|empty| !slot.takes_any && untyped.need_a_let_type(empty));
        sites.add_lets(empty_lets.map(|empty| empty.local));
        for entry in untyped.of(slot) {
            sites.extend(self.sites_of(entry, held));
        }
        sites
    }

    fn sites_of(&self, entry: &SlotEntry, held: &HeldTypes) -> WrittenSites {
        if held.is_a_lending_closure(entry) {
            return FunctionSources::new(self.slots).sites_of_the_closure(entry);
        }
        let called = self.called_locals(entry, held);
        if called.is_empty() {
            FunctionSources::new(self.slots).sites_of(entry)
        } else {
            called
        }
    }

    fn called_locals(&self, entry: &SlotEntry, held: &HeldTypes) -> WrittenSites {
        let mut sites = WrittenSites::default();
        if let SlotSource::Slot(value) = entry.source
            && held.fixes_one_argument(value)
        {
            sites.add_lets(FunctionSources::new(self.slots).locals_behind(value));
        }
        sites
    }
}
