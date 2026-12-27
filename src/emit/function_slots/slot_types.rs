mod called_locals;

use super::empty_let::EmptyLet;
use super::function_slot::FunctionSlot;
use super::function_sources::FunctionSources;
use super::held_types::HeldTypes;
use super::known_parameters::KnownParameters;
use super::slot_arena::SlotArena;
use super::slot_entry::SlotEntry;
use super::untyped_entries::UntypedEntries;
use super::written_sites::WrittenSites;
use crate::core::BindingId;
use called_locals::CalledLocals;

pub(in crate::emit) struct SlotTypes<'s> {
    slots: &'s SlotArena,
    sites: WrittenSites,
}

impl<'s> SlotTypes<'s> {
    pub(super) fn written_for(slots: &'s SlotArena) -> WrittenSites {
        Self::settled(slots).sites
    }

    pub(in crate::emit) fn shared_results(slots: &'s SlotArena) -> Vec<BindingId> {
        let types = Self::settled(slots);
        KnownParameters::held_types(slots, &types.sites).shared_results()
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
        let held = KnownParameters::held_types(self.slots, &self.sites);
        let mut sites = WrittenSites::default();
        for (_, slot) in (self.slots.all()).filter(|(id, _)| held.needs_type(*id)) {
            sites.extend(self.sites_for(slot, &held));
        }
        sites
    }

    fn sites_for(&self, slot: &FunctionSlot, held: &HeldTypes) -> WrittenSites {
        let mut sites = WrittenSites::default();
        let untyped = UntypedEntries::new(self.slots, held);
        let empty_lets = (slot.entries().empty_lets().iter())
            .filter(|empty| !slot.place().takes_any() && untyped.need_a_let_type(empty));
        sites.add_lets(empty_lets.map(EmptyLet::local));
        sites.extend(CalledLocals::new(self.slots, held).fixed_before(slot));
        for entry in untyped.of(slot) {
            sites.extend(self.sites_of(entry, held));
        }
        sites
    }

    fn sites_of(&self, entry: &SlotEntry, held: &HeldTypes) -> WrittenSites {
        if held.is_a_lending_closure(entry) {
            return FunctionSources::new(self.slots).sites_of_the_closure(entry);
        }
        let called = CalledLocals::new(self.slots, held).behind(entry);
        if called.is_empty() {
            FunctionSources::new(self.slots).sites_of(entry)
        } else {
            called
        }
    }
}
