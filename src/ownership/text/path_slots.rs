use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_value::TextValue;
use super::type_path::TypePath;
use crate::types::{AccessPath, AccessStep};

pub struct PathSlots<'v> {
    path: &'v AccessPath<TextValue>,
    item: &'v TextValue,
}

impl<'v> PathSlots<'v> {
    const KEY: usize = 0;
    const VALUE: usize = 1;
    const ELEMENT: usize = 0;

    pub fn new(path: &'v AccessPath<TextValue>, item: &'v TextValue) -> Self {
        Self { path, item }
    }

    pub fn placements(&self, base: Slot) -> Vec<(Slot, &'v TextValue)> {
        let mut placed = Vec::new();
        let mut slot = base;
        for step in self.path.steps() {
            slot = match step {
                AccessStep::Field(owner, label) => {
                    Slot::from(SlotOwner::Field(*owner, label.name.clone()))
                }
                AccessStep::Index(_) => Self::part(&slot, Self::ELEMENT),
                AccessStep::MapKey(key) => {
                    placed.push((Self::part(&slot, Self::KEY), key));
                    Self::part(&slot, Self::VALUE)
                }
            };
        }
        placed.push((slot, self.item));
        placed
    }

    fn part(slot: &Slot, part: usize) -> Slot {
        slot.nested(&TypePath::default().child(part))
    }
}
