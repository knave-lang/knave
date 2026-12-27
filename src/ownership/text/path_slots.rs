use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_value::TextValue;
use super::type_path::TypePath;
use crate::types::{AccessPath, AccessStep};

pub struct PathSlots<'v> {
    path: &'v AccessPath<TextValue>,
}

impl<'v> PathSlots<'v> {
    const KEY: usize = 0;
    const VALUE: usize = 1;
    const ELEMENT: usize = 0;

    pub fn new(path: &'v AccessPath<TextValue>) -> Self {
        Self { path }
    }

    pub fn item_slot(&self, base: Slot) -> Slot {
        let mut slot = base;
        for step in self.path.steps() {
            slot = Self::entered(step, &slot);
        }
        slot
    }

    pub fn placements(&self, base: Slot, item: &'v TextValue) -> Vec<(Slot, &'v TextValue)> {
        let mut placed = Vec::new();
        let mut slot = base;
        for step in self.path.steps() {
            if let AccessStep::MapKey(key) = step {
                placed.push((Self::part(&slot, Self::KEY), key));
            }
            slot = Self::entered(step, &slot);
        }
        placed.push((slot, item));
        placed
    }

    fn entered(step: &AccessStep<TextValue>, slot: &Slot) -> Slot {
        match step {
            AccessStep::Field(owner, label) => {
                Slot::from(SlotOwner::Field(*owner, label.name.clone()))
            }
            AccessStep::Index(_) => Self::part(slot, Self::ELEMENT),
            AccessStep::MapKey(_) => Self::part(slot, Self::VALUE),
        }
    }

    fn part(slot: &Slot, part: usize) -> Slot {
        slot.nested(&TypePath::default().child(part))
    }
}
