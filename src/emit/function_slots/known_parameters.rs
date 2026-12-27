use rustc_hash::FxHashSet;

use super::function_slot::FunctionSlot;
use super::held_types::HeldTypes;
use super::slot_arena::SlotArena;
use super::slot_type::SlotType;
use super::written_sites::WrittenSites;
use crate::types::{Type, TypeVar};

pub(super) struct KnownParameters<'h, 's> {
    slots: &'s SlotArena,
    held: &'h HeldTypes<'s>,
}

impl<'s> KnownParameters<'_, 's> {
    pub(super) fn held_types(slots: &'s SlotArena, sites: &'s WrittenSites) -> HeldTypes<'s> {
        let held = HeldTypes::filled(slots, sites, FxHashSet::default());
        let settled = KnownParameters { slots, held: &held }.settled_functions();
        HeldTypes::filled(slots, sites, settled)
    }

    fn settled_functions(&self) -> FxHashSet<TypeVar> {
        (self.slots.all())
            .filter(|(_, slot)| self.has_known_parameters(slot))
            .map(|(id, _)| id)
            .collect()
    }

    fn has_known_parameters(&self, slot: &FunctionSlot) -> bool {
        let parameters = slot.known().signature().and_then(Type::parameters);
        (parameters.unwrap_or_default().iter()).all(|parameter| match parameter {
            Type::Var(parameter) => self.is_known(*parameter),
            _ => true,
        })
    }

    fn is_known(&self, parameter: TypeVar) -> bool {
        match self.held.get(parameter) {
            Some(SlotType::Unknown) => false,
            Some(SlotType::Pointer) => self.begins_settled(self.slots.get(parameter)),
            _ => true,
        }
    }

    fn begins_settled(&self, slot: &FunctionSlot) -> bool {
        (slot.entries().first()).is_none_or(|entry| self.held.is_settled(&entry))
    }
}
