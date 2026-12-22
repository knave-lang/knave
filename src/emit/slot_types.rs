use super::function_slot::FunctionSlot;
use super::function_sources::FunctionSources;
use super::held_types::HeldTypes;
use super::slot_arena::SlotArena;
use super::slot_entry::SlotSource;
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
        self.sites.extend(self.needed_sites());
        self.sites.count() > written
    }

    fn needed_sites(&self) -> WrittenSites {
        let held = HeldTypes::of(self.slots, &self.sites);
        let mut sites = WrittenSites::default();
        for (_, slot) in
            (self.slots.all()).filter(|(id, slot)| !slot.takes_any && held.needs_type(*id))
        {
            sites.extend(self.unsettled_sites(slot, &held));
            sites.extend(self.called_locals(slot, &held));
        }
        sites
    }

    fn unsettled_sites(&self, slot: &FunctionSlot, held: &HeldTypes) -> WrittenSites {
        let mut sites = WrittenSites::default();
        for entry in slot.entries.iter().filter(|entry| !held.is_settled(entry)) {
            sites.add_lets(slot.empty_lets.iter().copied());
            sites.extend(FunctionSources::new(self.slots).sites_of(entry));
        }
        sites
    }

    fn called_locals(&self, slot: &FunctionSlot, held: &HeldTypes) -> WrittenSites {
        let mut sites = WrittenSites::default();
        for entry in &slot.entries {
            if let SlotSource::Slot(value) = entry.source
                && held.takes_a_known_function(value)
            {
                sites.add_lets(FunctionSources::new(self.slots).locals_behind(value));
            }
        }
        sites
    }
}
