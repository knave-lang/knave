use crate::core::FieldLabel;
use crate::ownership::text::fields::text_fields::TextFields;
use crate::ownership::text::retyping::layers::coerced_layers::CoercedLayers;
use crate::ownership::text::retyping::slot_types::SlotTypes;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_position::TextPositions;
use crate::types::{Type, TypedProgram};

pub struct FieldReadType<'r, 'g> {
    fields: TextFields<'r>,
    slots: SlotTypes<'r, 'g>,
    label: &'r FieldLabel,
}

impl<'r, 'g> FieldReadType<'r, 'g> {
    pub fn new(program: &'r TypedProgram, slots: SlotTypes<'r, 'g>, label: &'r FieldLabel) -> Self {
        Self {
            fields: TextFields::new(program),
            slots,
            label,
        }
    }

    pub fn field(&self, owner: &Type) -> Option<Type> {
        self.fields.field_of(owner, self.label)
    }

    pub fn decided(&self, (checked, owner): (Option<Type>, &Type), read: &Type) -> Type {
        let (Some(checked), Some(field)) = (checked, self.field(owner)) else {
            return self.trait_read(read);
        };
        if !TextPositions::holds_text(&field) {
            return read.clone();
        }
        match read {
            Type::Ref(lifetime, _) if read.reference_depth() > checked.reference_depth() => {
                Type::Ref(*lifetime, Box::new(field))
            }
            _ => CoercedLayers::between(Some(&checked), read).off(&field),
        }
    }

    fn trait_read(&self, read: &Type) -> Type {
        match self.fields.trait_owner(&self.label.name) {
            Some(owner) => {
                (self.slots).decided(&SlotOwner::Field(owner, self.label.name.clone()), read)
            }
            None => read.clone(),
        }
    }
}
