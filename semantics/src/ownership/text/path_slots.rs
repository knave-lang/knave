use std::rc::Rc;

use super::fields::entered_slot::EnteredSlot;
use super::slot::Slot;
use super::text_types::TextTypes;
use super::text_value::TextValue;
use crate::core::BindingId;
use crate::types::{AccessPath, AccessStep};

pub struct PathSlots<'v, 'p> {
    path: &'v AccessPath<TextValue>,
    types: TextTypes<'p>,
}

impl<'v, 'p> PathSlots<'v, 'p> {
    const KEY: usize = 0;
    const VALUE: usize = 1;
    const ELEMENT: usize = 0;

    pub fn new(path: &'v AccessPath<TextValue>, types: TextTypes<'p>) -> Self {
        Self { path, types }
    }

    pub fn item_slot(&self, base: Slot) -> Slot {
        (self.path.steps().iter())
            .fold(EnteredSlot::from(base), |entered, step| {
                self.entered(step, entered)
            })
            .settled()
    }

    pub fn placements(&self, base: Slot, item: &'v TextValue) -> Vec<(Slot, &'v TextValue)> {
        let mut placed = Vec::new();
        let mut entered = EnteredSlot::from(base);
        for step in self.path.steps() {
            if let AccessStep::MapKey(key) = step {
                placed.push((entered.part(Self::KEY).settled(), key));
            }
            entered = self.entered(step, entered);
        }
        placed.push((entered.settled(), item));
        placed
    }

    fn entered(&self, step: &AccessStep<TextValue>, slot: EnteredSlot) -> EnteredSlot {
        match step {
            AccessStep::Field(owner, label) => self.field(slot, (*owner, &label.name)),
            AccessStep::Index(_) => slot.part(Self::ELEMENT),
            AccessStep::MapKey(_) => slot.part(Self::VALUE),
        }
    }

    fn field(&self, structure: EnteredSlot, (owner, name): (BindingId, &Rc<str>)) -> EnteredSlot {
        structure.field((owner, name), self.types.fields().arguments(owner, name))
    }
}
