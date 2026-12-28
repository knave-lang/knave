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

#[cfg(test)]
mod tests {
    use super::KnownParameters;
    use crate::core::BindingId;
    use crate::emit::function_slots::function_slot::FunctionSlot;
    use crate::emit::function_slots::known_function::KnownFunction;
    use crate::emit::function_slots::slot_arena::SlotArena;
    use crate::emit::function_slots::slot_entries::SlotEntries;
    use crate::emit::function_slots::slot_entry::{SlotSource, TypeReach};
    use crate::emit::function_slots::slot_place::SlotPlace;
    use crate::emit::function_slots::slot_signature::SlotSignature;
    use crate::emit::function_slots::slot_type::SlotType;
    use crate::emit::function_slots::written_sites::WrittenSites;
    use crate::types::Type;

    #[test]
    fn a_parameter_that_only_a_typed_let_holds_is_known() {
        let [local, function] = [1, 2].map(BindingId::from_index);
        let mut slots = SlotArena::default();
        let parameter = slots.add(FunctionSlot::default());
        (slots.get_mut(parameter)).enter(SlotEntries::of_empty_let(local));
        let signature = SlotSignature::new(vec![Type::Var(parameter)], Type::unit());
        let known = KnownFunction::from(signature);
        let taker = slots.add(FunctionSlot::new(SlotPlace::default(), known));
        let source = SlotSource::Known(SlotType::TakesFunction(function));
        slots.enter(taker, source, TypeReach::Open);
        let mut sites = WrittenSites::default();
        sites.add_lets([local]);
        let types = KnownParameters::held_types(&slots, &sites);
        assert!(types.get(taker) == Some(SlotType::Named(function)));
    }
}
