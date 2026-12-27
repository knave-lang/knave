use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::emit::function_slots::function_slot::FunctionSlot;
use crate::emit::function_slots::function_sources::FunctionSources;
use crate::emit::function_slots::held_types::HeldTypes;
use crate::emit::function_slots::slot_arena::SlotArena;
use crate::emit::function_slots::slot_entry::{SlotEntry, SlotSource, TypeReach};
use crate::emit::function_slots::slot_type::SlotType;
use crate::emit::function_slots::written_sites::WrittenSites;
use crate::types::{Type, TypeVar};

pub(super) struct CalledLocals<'h, 's> {
    slots: &'s SlotArena,
    held: &'h HeldTypes<'s>,
}

impl<'h, 's> CalledLocals<'h, 's> {
    pub(super) fn new(slots: &'s SlotArena, held: &'h HeldTypes<'s>) -> Self {
        Self { slots, held }
    }

    pub(super) fn behind(&self, entry: &SlotEntry) -> WrittenSites {
        match entry.source {
            SlotSource::Slot(value) if self.fixes_one_argument(value) => self.lets_behind(value),
            _ => WrittenSites::default(),
        }
    }

    pub(super) fn fixed_before(&self, slot: &FunctionSlot) -> WrittenSites {
        let mut sites = WrittenSites::default();
        for entry in slot.entries().all() {
            if let SlotSource::Slot(value) = entry.source
                && self.is_fixed_before(value)
            {
                sites.extend(self.lets_behind(value));
            }
        }
        sites
    }

    fn is_fixed_before(&self, value: TypeVar) -> bool {
        self.held.get(value) != Some(SlotType::Pointer)
            && FunctionSources::new(self.slots).are_called_behind(value)
            && (self.takes_two_functions(value) || self.takes_a_known_function(value))
    }

    fn fixes_one_argument(&self, value: TypeVar) -> bool {
        self.held.needs_type(value) || self.takes_a_known_function(value)
    }

    fn takes_a_known_function(&self, value: TypeVar) -> bool {
        self.function_parameters(value).any(|parameter| {
            matches!(
                self.held.get(parameter),
                Some(SlotType::Named(_) | SlotType::Unnamed(_) | SlotType::LendingClosure(_))
            )
        })
    }

    fn takes_two_functions(&self, value: TypeVar) -> bool {
        self.function_parameters(value).any(|parameter| {
            self.held.get(parameter) == Some(SlotType::Pointer) && !self.begins_settled(parameter)
        })
    }

    fn begins_settled(&self, parameter: TypeVar) -> bool {
        (self.slots.get(parameter).entries().first())
            .is_some_and(|entry| self.held.is_settled(&entry))
    }

    fn function_parameters(&self, value: TypeVar) -> impl Iterator<Item = TypeVar> {
        let signature = self.slots.get(value).known().signature();
        let parameters = signature.and_then(Type::parameters).unwrap_or_default();
        parameters.iter().filter_map(|parameter| match parameter {
            Type::Var(parameter) => Some(*parameter),
            _ => None,
        })
    }

    fn lets_behind(&self, value: TypeVar) -> WrittenSites {
        let mut sites = WrittenSites::default();
        sites.add_lets(self.locals_behind(value, &mut FxHashSet::default()));
        sites
    }

    fn locals_behind(&self, value: TypeVar, visited: &mut FxHashSet<TypeVar>) -> Vec<BindingId> {
        if !visited.insert(self.slots.find(value)) {
            return Vec::new();
        }
        (self.slots.get(value).entries().all().iter())
            .filter(|entry| !self.held.is_settled(entry))
            .flat_map(|entry| self.locals_through(entry, visited))
            .collect()
    }

    fn locals_through(
        &self,
        entry: &SlotEntry,
        visited: &mut FxHashSet<TypeVar>,
    ) -> Vec<BindingId> {
        let mut locals = match entry.source {
            SlotSource::Slot(value) => self.locals_behind(value, visited),
            SlotSource::Known(_) => Vec::new(),
        };
        if let (TypeReach::Let(local), []) = (entry.reach, locals.as_slice()) {
            locals.push(local);
        }
        locals
    }
}
