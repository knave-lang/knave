use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::text_value::TextValue;
use super::type_path::TypePath;
use crate::types::{AccessPath, AccessStep};

pub struct PathSlots<'v> {
    path: &'v AccessPath,
    keys: &'v [TextValue],
}

impl<'v> PathSlots<'v> {
    const KEY: usize = 0;
    const VALUE: usize = 1;
    const ELEMENT: usize = 0;

    pub fn new(path: &'v AccessPath, keys: &'v [TextValue]) -> Self {
        Self { path, keys }
    }

    pub fn placements(&self, base: Slot, item: &'v TextValue) -> Vec<(Slot, &'v TextValue)> {
        let mut placed = Vec::new();
        let mut slot = base;
        for (step, key) in self.path.with_keys(self.keys) {
            slot = match step {
                AccessStep::Field(owner, label) => {
                    Slot::from(SlotOwner::Field(*owner, label.name.clone()))
                }
                AccessStep::Index => Self::part(&slot, Self::ELEMENT),
                AccessStep::MapKey => {
                    placed.extend(key.map(|key| (Self::part(&slot, Self::KEY), key)));
                    Self::part(&slot, Self::VALUE)
                }
            };
        }
        placed.push((slot, item));
        placed
    }

    fn part(slot: &Slot, part: usize) -> Slot {
        slot.nested(&TypePath::default().child(part))
    }
}
