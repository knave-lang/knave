use super::slot::Slot;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotOrigin<'t> {
    Lifetime(Lifetime),
    Generic(GenericId),
    Function(&'t Type),
    Captures,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeSlot<'t> {
    pub slot: Slot,
    pub origin: SlotOrigin<'t>,
}

impl TypeSlot<'_> {
    pub fn is_beneath(&self, reference: &Self) -> bool {
        self.slot != reference.slot
            && self
                .slot
                .within(Slot::beneath(reference.slot.path()))
                .is_some()
    }

    pub fn references_above<'s>(&'s self, slots: &'s [Self]) -> impl Iterator<Item = &'s Self> {
        slots.iter().filter(|reference| {
            matches!(reference.origin, SlotOrigin::Lifetime(_)) && self.is_beneath(reference)
        })
    }

    pub fn region(&self) -> Slot {
        match self.origin {
            SlotOrigin::Lifetime(_) => self.slot,
            _ => Slot::beneath(self.slot.path()),
        }
    }
}
