use super::known_function::KnownFunction;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource};
use crate::types::TypeVar;

pub(super) struct SlotCalls<'s> {
    slots: &'s mut SlotArena,
}

impl<'s> SlotCalls<'s> {
    pub(super) fn new(slots: &'s mut SlotArena) -> Self {
        Self { slots }
    }

    pub(super) fn mark(&mut self, called: TypeVar) {
        let slot = self.slots.get_mut(called);
        if slot.known().is_called() {
            return;
        }
        slot.learn(KnownFunction::called());
        if let [
            SlotEntry {
                source: SlotSource::Slot(value),
                ..
            },
        ] = *slot.entries().all()
        {
            self.mark(value);
        }
    }
}
