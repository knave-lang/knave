use super::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::type_path::PathParts;

pub struct SlotDepth<'s>(&'s Slot);

impl<'s> SlotDepth<'s> {
    pub fn of(slot: &'s Slot) -> Self {
        Self(slot)
    }

    pub fn is_inside_a_value(&self) -> bool {
        let path = PathParts::of(&self.0.path);
        match self.0.owner {
            SlotOwner::Query(_) | SlotOwner::Argument(_) => false,
            SlotOwner::TraitMethod(_) => !path.are_one_step(),
            _ => !self.0.is_whole(),
        }
    }
}
