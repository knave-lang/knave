use super::empty_let::EmptyLet;
use super::function_slot::FunctionSlot;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotSource, TypeReach};
use super::slot_type::SlotType;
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
            _ => self.equate(from, to),
        }
    }

    fn flow_function(&mut self, value: TypeVar, slot: TypeVar, reach: TypeReach) {
        self.equate_signatures(value, slot);
        self.equate_origins(value, slot);
        let slot = self.held_in(slot);
        (self.slots).enter(slot, SlotSource::Slot(value), reach);
        let FunctionSlot {
            signature, origin, ..
        } = self.slots.get(value);
        let (signature, origin) = (signature.clone(), origin.clone());
        let slot = self.slots.get_mut(slot);
        slot.signature = slot.signature.take().or(signature);
        slot.origin = slot.origin.take().or(origin);
    }

    fn held_in(&self, slot: TypeVar) -> TypeVar {
        let slot = self.slots.find(slot);
        (self.slots.get(slot).holder).map_or(slot, |holder| self.held_in(holder))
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
            self.slots.get(left).signature.clone(),
            self.slots.get(right).signature.clone(),
        );
        if let (Some(left), Some(right)) = signatures {
            self.equate_parts(&left, &right);
        }
    }

    fn equate_origins(&mut self, left: TypeVar, right: TypeVar) {
        let origins = (
            self.slots.get(left).origin.clone(),
            self.slots.get(right).origin.clone(),
        );
        if let (Some(left), Some(right)) = origins {
            for (left, right) in left.iter().zip(&right) {
                self.share_argument(left, right);
            }
        }
    }

    fn share_argument(&mut self, left: &Type, right: &Type) {
        if let (Type::Var(left), Type::Var(right)) = (left, right) {
            self.slots.join(*left, *right);
            self.slots.get_mut(*left).takes_any = false;
        }
    }

    fn equate_parts(&mut self, left: &Type, right: &Type) {
        for (left, right) in left.parts().into_iter().zip(right.parts()) {
            self.equate(left, right);
        }
    }

    pub(super) fn merged(&mut self, values: Vec<Type>, reach: TypeReach) -> Option<Type> {
        let mut values = values.into_iter();
        let first = values.next()?;
        let Type::Var(_) = first else {
            values.for_each(|value| self.equate(&first, &value));
            return Some(first);
        };
        let merged = Type::Var(self.slots.add(FunctionSlot {
            takes_any: true,
            ..FunctionSlot::default()
        }));
        self.flow(&first, &merged, reach);
        values.for_each(|value| self.flow(&value, &merged, reach));
        Some(merged)
    }

    pub(super) fn bind_let(&mut self, shape: &Type, reach: TypeReach) {
        for slot in self.empty_slots(shape) {
            match reach {
                TypeReach::Let(local) => self
                    .slots
                    .get_mut(slot)
                    .empty_lets
                    .push(EmptyLet::of(local)),
                TypeReach::Written => {
                    (self.slots).enter(slot, SlotSource::Known(SlotType::Pointer), reach);
                }
                TypeReach::Open | TypeReach::AfterSibling => {}
            }
        }
    }

    fn empty_slots(&self, shape: &Type) -> Vec<TypeVar> {
        (SlotView::slots_in(shape).into_iter())
            .filter(|slot| self.slots.get(*slot).entries.is_empty())
            .collect()
    }

    pub(super) fn is_begun(&self, declared: &Type) -> bool {
        self.holds_begun(declared) || self.returns_begun(declared)
    }

    fn holds_begun(&self, shape: &Type) -> bool {
        (SlotView::slots_in(shape).into_iter()).any(|slot| {
            let slot = self.slots.get(slot);
            !slot.entries.is_empty() || !slot.empty_lets.is_empty()
        })
    }

    fn returns_begun(&self, function: &Type) -> bool {
        let Type::Var(slot) = function else {
            return false;
        };
        match &self.slots.get(*slot).signature {
            Some(Type::Function(_, _, result)) => self.holds_begun(result),
            _ => false,
        }
    }

    pub(super) fn shares_slot(&self, left: &Type, right: &Type) -> bool {
        let slots = |shape| SlotView::slots_in(shape).into_iter();
        slots(left)
            .any(|slot| slots(right).any(|other| self.slots.find(slot) == self.slots.find(other)))
    }
}
