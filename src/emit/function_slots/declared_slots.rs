use super::slot_shapes::SlotShapes;
use super::slot_type::SlotType;
use crate::types::{DeclaredParts, Type};

pub(super) struct DeclaredSlots<'s> {
    shapes: SlotShapes<'s>,
}

impl<'s> DeclaredSlots<'s> {
    pub(super) fn new(shapes: SlotShapes<'s>) -> Self {
        Self { shapes }
    }

    pub(super) fn of(&mut self, parts: Option<DeclaredParts<'_>>, holder: &Type) -> Vec<Type> {
        let parts = parts.map(|parts| parts.of_holder(holder));
        (parts.into_iter().flatten())
            .map(|part| self.shapes.holding(&part, SlotType::Pointer))
            .collect()
    }
}
