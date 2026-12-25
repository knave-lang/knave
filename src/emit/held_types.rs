use rustc_hash::{FxHashMap, FxHashSet};

use super::empty_let::EmptyLet;
use super::function_slot::FunctionSlot;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource, TypeReach};
use super::slot_type::SlotType;
use super::written_sites::WrittenSites;
use crate::core::BindingId;
use crate::types::{Type, TypeVar};

pub(super) struct HeldTypes<'s> {
    slots: &'s SlotArena,
    sites: &'s WrittenSites,
    held: FxHashMap<TypeVar, SlotType>,
    settled_functions: FxHashSet<TypeVar>,
}

impl<'s> HeldTypes<'s> {
    pub(super) fn of(slots: &'s SlotArena, sites: &'s WrittenSites) -> Self {
        let mut types = Self {
            slots,
            sites,
            held: FxHashMap::default(),
            settled_functions: FxHashSet::default(),
        };
        types.fill();
        types.settled_functions = types.functions_with_known_parameters();
        types.held.clear();
        types.fill();
        types
    }

    fn fill(&mut self) {
        while self.changes_one() {}
    }

    fn changes_one(&mut self) -> bool {
        let mut changes = false;
        for (id, slot) in self.slots.all() {
            if let Some(held) = self.joined(id, slot) {
                changes |= self.held.insert(id, held) != Some(held);
            }
        }
        changes
    }

    fn joined(&self, id: TypeVar, slot: &FunctionSlot) -> Option<SlotType> {
        if self.is_typed_by_a_let(slot) {
            return Some(SlotType::Pointer);
        }
        if slot.entries.is_empty() {
            return Some(SlotType::Unknown);
        }
        let held = (slot.entries.iter())
            .filter_map(|entry| self.entered(entry))
            .reduce(SlotType::joined)?;
        Some(match held {
            SlotType::TakesFunction(function) if self.settled_functions.contains(&id) => {
                SlotType::Named(function)
            }
            _ => held,
        })
    }

    fn is_typed_by_a_let(&self, slot: &FunctionSlot) -> bool {
        (slot.empty_lets.iter()).any(|empty| self.sites.has_let(empty.local))
    }

    fn functions_with_known_parameters(&self) -> FxHashSet<TypeVar> {
        (self.slots.all())
            .filter(|(_, slot)| self.has_known_parameters(slot))
            .map(|(id, _)| id)
            .collect()
    }

    fn has_known_parameters(&self, slot: &FunctionSlot) -> bool {
        let parameters = slot.signature.as_ref().and_then(Type::parameters);
        (parameters.unwrap_or_default().iter()).all(|parameter| match parameter {
            Type::Var(parameter) => self.is_known(*parameter),
            _ => true,
        })
    }

    fn is_known(&self, parameter: TypeVar) -> bool {
        match self.get(parameter) {
            Some(SlotType::Unknown) => false,
            Some(SlotType::Pointer) => self.begins_settled(self.slots.get(parameter)),
            _ => true,
        }
    }

    pub(super) fn shared_constructors(&self) -> Vec<BindingId> {
        (self.slots.all())
            .flat_map(|(id, slot)| (slot.entries.iter()).map(move |entry| (id, entry)))
            .filter_map(|(id, entry)| self.shared_constructor(id, entry))
            .collect()
    }

    fn shared_constructor(&self, slot: TypeVar, entry: &SlotEntry) -> Option<BindingId> {
        match self.held_by(entry.source)? {
            held @ SlotType::Constructed(constructor)
                if self.is_typed(entry.reach) || self.get(slot) != Some(held) =>
            {
                Some(constructor)
            }
            _ => None,
        }
    }

    pub(super) fn fixes_one_argument(&self, value: TypeVar) -> bool {
        self.needs_type(value) || self.takes_a_known_function(value)
    }

    fn takes_a_known_function(&self, value: TypeVar) -> bool {
        let signature = self.slots.get(value).signature.as_ref();
        let parameters = signature.and_then(Type::parameters).unwrap_or_default();
        parameters.iter().any(|parameter| {
            matches!(parameter, Type::Var(parameter) if matches!(
                self.get(*parameter),
                Some(SlotType::Named(_) | SlotType::Unnamed(_))
            ))
        })
    }

    pub(super) fn needs_type(&self, slot: TypeVar) -> bool {
        matches!(
            self.get(slot),
            Some(SlotType::Pointer | SlotType::TakesFunction(_))
        )
    }

    fn begins_settled(&self, slot: &FunctionSlot) -> bool {
        (slot.entries.first()).is_none_or(|entry| self.is_settled(entry))
    }

    pub(super) fn needs_let_type(&self, empty: &EmptyLet) -> bool {
        (empty.first_entry).is_some_and(|entry| !self.is_settled(&entry))
    }

    pub(super) fn is_settled(&self, entry: &SlotEntry) -> bool {
        self.entered(entry) == Some(SlotType::Pointer)
    }

    fn entered(&self, entry: &SlotEntry) -> Option<SlotType> {
        let held = self.held_by(entry.source)?;
        Some(if self.is_typed(entry.reach) {
            SlotType::Pointer
        } else {
            held
        })
    }

    fn held_by(&self, source: SlotSource) -> Option<SlotType> {
        match source {
            SlotSource::Known(held) => Some(held),
            SlotSource::Slot(value) => self.get(value),
        }
    }

    fn is_typed(&self, reach: TypeReach) -> bool {
        match reach {
            TypeReach::Let(local) => self.sites.has_let(local),
            TypeReach::Written => true,
            TypeReach::Open | TypeReach::AfterSibling => false,
        }
    }

    fn get(&self, slot: TypeVar) -> Option<SlotType> {
        self.held.get(&self.slots.find(slot)).copied()
    }
}
