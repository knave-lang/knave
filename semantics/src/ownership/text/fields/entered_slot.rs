use std::rc::Rc;

use crate::core::BindingId;
use crate::ownership::text::fields::field_arguments::FieldArguments;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::type_path::TypePath;

pub struct EnteredSlot {
    slot: Slot,
    path: TypePath,
    arguments: Option<(Slot, FieldArguments)>,
}

impl EnteredSlot {
    pub fn field(self, (owner, name): (BindingId, &Rc<str>), arguments: FieldArguments) -> Self {
        Self {
            slot: Slot::from(SlotOwner::Field(owner, Rc::clone(name))),
            path: TypePath::default(),
            arguments: Some((self.settled(), arguments)),
        }
    }

    pub fn part(&self, part: usize) -> Self {
        Self {
            slot: self.slot.clone(),
            path: self.path.child(part),
            arguments: self.arguments.clone(),
        }
    }

    pub fn settled(&self) -> Slot {
        (self.arguments.as_ref())
            .and_then(|(structure, arguments)| {
                Some(structure.nested(&arguments.argument_path(&self.path)?))
            })
            .unwrap_or_else(|| self.slot.nested(&self.path))
    }
}

impl From<Slot> for EnteredSlot {
    fn from(slot: Slot) -> Self {
        Self {
            slot,
            path: TypePath::default(),
            arguments: None,
        }
    }
}
