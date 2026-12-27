use rustc_hash::FxHashSet;

use super::closure_origin::ClosureOrigin;
use super::empty_let::EmptyLet;
use super::function_slot::FunctionSlot;
use super::held_types::HeldTypes;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource};

pub(super) struct UntypedEntries<'h, 's> {
    slots: &'s SlotArena,
    held: &'h HeldTypes<'s>,
}

impl<'h, 's> UntypedEntries<'h, 's> {
    pub(super) fn new(slots: &'s SlotArena, held: &'h HeldTypes<'s>) -> Self {
        Self { slots, held }
    }

    pub(super) fn of<'e>(&self, slot: &'e FunctionSlot) -> Vec<&'e SlotEntry> {
        if slot.place().takes_any() {
            self.lending_closures_in(slot)
        } else {
            (slot.entries().all().iter())
                .filter(|entry| !self.held.is_settled(entry))
                .collect()
        }
    }

    fn lending_closures_in<'e>(&self, slot: &'e FunctionSlot) -> Vec<&'e SlotEntry> {
        let origin = ClosureOrigin::new(self.slots);
        let is_typed_by_the_first = slot.place().is_list() && self.begins_typed(slot);
        (slot.entries().all().iter().enumerate())
            .filter(|(position, entry)| {
                let takes_the_first_type = *position > 0 && origin.is_written_at(entry);
                !(is_typed_by_the_first && takes_the_first_type)
            })
            .map(|(_, entry)| entry)
            .filter(|entry| self.held.is_a_lending_closure(entry))
            .collect()
    }

    fn begins_typed(&self, slot: &FunctionSlot) -> bool {
        (slot.entries().first()).is_some_and(|entry| {
            self.held.is_settled(&entry) || self.held.is_a_lending_closure(&entry)
        })
    }

    pub(super) fn need_a_let_type(&self, empty: &EmptyLet) -> bool {
        (empty.first_entry()).is_some_and(|entry| {
            !self.held.is_settled(&entry)
                || self.begins_in_a_ring(entry)
                || self.choose_a_lending_closure(entry)
        })
    }

    fn begins_in_a_ring(&self, entry: SlotEntry) -> bool {
        let mut read = FxHashSet::default();
        let mut first = Some(entry);
        while let Some(SlotSource::Slot(value)) = first.map(|entry| entry.source) {
            if !read.insert(self.slots.find(value)) {
                return true;
            }
            first = self.slots.get(value).entries().first();
        }
        false
    }

    fn choose_a_lending_closure(&self, entry: SlotEntry) -> bool {
        let mut read = FxHashSet::default();
        let mut unread = vec![entry];
        while let Some(entry) = unread.pop() {
            if self.held.is_a_lending_closure(&entry) {
                return true;
            }
            if let SlotSource::Slot(value) = entry.source
                && read.insert(self.slots.find(value))
            {
                unread.extend(self.branches_of(self.slots.get(value)));
            }
        }
        false
    }

    fn branches_of(&self, slot: &FunctionSlot) -> Vec<SlotEntry> {
        if slot.place().takes_any() {
            slot.entries().all().to_vec()
        } else {
            Vec::new()
        }
    }
}
