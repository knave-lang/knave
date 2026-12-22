use super::function_slot::FunctionSlot;
use super::slot_entry::{SlotEntry, SlotSource, TypeReach};
use crate::types::TypeVar;

#[derive(Default)]
pub(super) struct SlotArena {
    slots: Vec<FunctionSlot>,
}

impl SlotArena {
    pub(super) fn add(&mut self, slot: FunctionSlot) -> TypeVar {
        self.slots.push(slot);
        TypeVar::new(self.slots.len() - 1)
    }

    pub(super) fn enter(&mut self, slot: TypeVar, source: SlotSource, reach: TypeReach) {
        self.get_mut(slot).entries.push(SlotEntry { source, reach });
    }

    pub(super) fn join(&mut self, kept: TypeVar, joined: TypeVar) {
        let (kept, joined) = (self.find(kept), self.find(joined));
        if kept == joined {
            return;
        }
        let slot = std::mem::take(self.get_mut(joined));
        self.get_mut(joined).joined = Some(kept);
        let kept = self.get_mut(kept);
        kept.entries.extend(slot.entries);
        kept.empty_lets.extend(slot.empty_lets);
        kept.pointer_of.extend(slot.pointer_of);
        kept.signature = kept.signature.take().or(slot.signature);
        kept.origin = kept.origin.take().or(slot.origin);
    }

    pub(super) fn find(&self, slot: TypeVar) -> TypeVar {
        self.slots[slot.index()]
            .joined
            .map_or(slot, |joined| self.find(joined))
    }

    pub(super) fn get(&self, slot: TypeVar) -> &FunctionSlot {
        &self.slots[self.find(slot).index()]
    }

    pub(super) fn get_mut(&mut self, slot: TypeVar) -> &mut FunctionSlot {
        let slot = self.find(slot).index();
        &mut self.slots[slot]
    }

    pub(super) fn all(&self) -> impl Iterator<Item = (TypeVar, &FunctionSlot)> {
        (self.slots.iter().enumerate()).map(|(index, slot)| (TypeVar::new(index), slot))
    }
}
