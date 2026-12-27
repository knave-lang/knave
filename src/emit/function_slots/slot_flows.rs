use super::function_slot::FunctionSlot;
use super::known_function::KnownFunction;
use super::part_reach::PartReach;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotSource, TypeReach};
use super::slot_place::SlotPlace;
use super::slot_signature::SlotSignature;
use super::slot_view::SlotView;
use crate::types::{Type, TypeVar};

pub(super) struct SlotFlows<'s> {
    slots: &'s mut SlotArena,
}

impl<'s> SlotFlows<'s> {
    pub(super) fn new(slots: &'s mut SlotArena) -> Self {
        Self { slots }
    }

    pub(super) fn flow(&mut self, from: &Type, to: &Type, reach: TypeReach) {
        match (from, to) {
            (Type::Var(value), Type::Var(slot)) => self.flow_function(*value, *slot, reach),
            _ => self.equate(to, from),
        }
    }

    fn flow_function(&mut self, value: TypeVar, slot: TypeVar, reach: TypeReach) {
        self.equate_signatures(value, slot);
        self.equate_origins(value, slot);
        let slot = self.held_in(slot);
        (self.slots).enter(slot, SlotSource::Slot(value), reach);
        let known = self.slots.get(value).known().before_a_call();
        self.slots.get_mut(slot).learn(known);
    }

    fn held_in(&self, slot: TypeVar) -> TypeVar {
        let slot = self.slots.find(slot);
        (self.slots.get(slot).place().holder()).map_or(slot, |holder| self.held_in(holder))
    }

    pub(super) fn equate(&mut self, left: &Type, right: &Type) {
        match (left.referent(), right.referent()) {
            (Type::Var(left), Type::Var(right)) => {
                self.equate_signatures(*left, *right);
                self.equate_origins(*left, *right);
                let (left, right) = (self.held_in(*left), self.held_in(*right));
                self.slots.join(left, right);
            }
            (left, right) => self.equate_parts(left, right),
        }
    }

    fn equate_signatures(&mut self, left: TypeVar, right: TypeVar) {
        let signatures = (
            self.slots.get(left).known().signature().cloned(),
            self.slots.get(right).known().signature().cloned(),
        );
        if let (Some(left), Some(right)) = signatures {
            self.equate_parts(&left, &right);
        }
    }

    fn equate_origins(&mut self, left: TypeVar, right: TypeVar) {
        let origins = (
            self.slots.get(left).known().origin().map(<[Type]>::to_vec),
            self.slots.get(right).known().origin().map(<[Type]>::to_vec),
        );
        if let (Some(left), Some(right)) = origins {
            for (left, right) in left.iter().zip(&right) {
                self.share_argument(left, right);
            }
        }
    }

    fn share_argument(&mut self, left: &Type, right: &Type) {
        if let (Type::Var(left), Type::Var(right)) = (left, right) {
            let shared = self.slots.add(FunctionSlot::default());
            self.slots.join(shared, *left);
            self.slots.join(shared, *right);
        }
    }

    fn equate_parts(&mut self, left: &Type, right: &Type) {
        for (left, right) in left.parts().into_iter().zip(right.parts()) {
            self.equate(left, right);
        }
    }

    pub(super) fn merged(
        &mut self,
        place: SlotPlace,
        values: Vec<Type>,
        reach: TypeReach,
    ) -> Option<Type> {
        let mut values = values.into_iter();
        let first = values.next()?;
        let Type::Var(_) = first else {
            values.for_each(|value| self.equate(&first, &value));
            return Some(first);
        };
        let merged =
            Type::Var((self.slots).add(FunctionSlot::new(place, KnownFunction::default())));
        self.flow(&first, &merged, reach);
        values.for_each(|value| self.flow(&value, &merged, reach));
        Some(merged)
    }

    pub(super) fn part_reach(&self, declared: &Type, reach: TypeReach) -> PartReach {
        let entry = if self.holds_begun(declared) {
            TypeReach::AfterSibling
        } else {
            reach
        };
        let value = if self.returns_begun(declared) {
            TypeReach::AfterSibling
        } else {
            entry
        };
        PartReach { entry, value }
    }

    pub(super) fn argument_reach(&self, declared: &Type, reach: TypeReach) -> PartReach {
        let part = self.part_reach(declared, reach);
        match (declared, reach) {
            (Type::Var(_), _) => part,
            (_, TypeReach::OpaqueResult) => PartReach {
                value: reach,
                ..part
            },
            _ => part,
        }
    }

    fn holds_begun(&self, shape: &Type) -> bool {
        let slots = SlotView::slots_in(shape);
        !slots.is_empty()
            && (slots.into_iter()).all(|slot| {
                let entries = self.slots.get(slot).entries();
                !entries.is_empty() || !entries.empty_lets().is_empty()
            })
    }

    fn returns_begun(&self, function: &Type) -> bool {
        let Type::Var(slot) = function else {
            return false;
        };
        let signature = self.slots.get(*slot).known().signature();
        (signature.and_then(SlotSignature::parts_of))
            .is_some_and(|(_, result)| self.holds_begun(result))
    }

    pub(super) fn shares_slot(&self, left: &Type, right: &Type) -> bool {
        let slots = |shape| SlotView::slots_in(shape).into_iter();
        slots(left)
            .any(|slot| slots(right).any(|other| self.slots.find(slot) == self.slots.find(other)))
    }
}
