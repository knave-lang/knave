use super::slot_origin::SlotOrigin;
use super::type_slots::TypeSlots;
use crate::types::Type;

#[derive(Default)]
pub struct FunctionFlow<'t> {
    taken: Vec<SlotOrigin<'t>>,
    given: Vec<SlotOrigin<'t>>,
}

impl<'t> FunctionFlow<'t> {
    pub fn of(function: SlotOrigin<'t>, slots: TypeSlots<'_>) -> Self {
        let mut flow = Self::default();
        flow.give(function, slots);
        flow
    }

    pub fn taken(&self) -> &[SlotOrigin<'t>] {
        &self.taken
    }

    pub fn given(&self) -> &[SlotOrigin<'t>] {
        &self.given
    }

    fn give(&mut self, origin: SlotOrigin<'t>, slots: TypeSlots<'_>) {
        self.given.push(origin);
        if let SlotOrigin::Function(Type::Function(_, parameters, result)) = origin {
            for slot in slots.of(result) {
                self.give(slot.origin(), slots);
            }
            for slot in parameters.iter().flat_map(|parameter| slots.of(parameter)) {
                self.take(slot.origin(), slots);
            }
        }
    }

    fn take(&mut self, origin: SlotOrigin<'t>, slots: TypeSlots<'_>) {
        std::mem::swap(&mut self.taken, &mut self.given);
        self.give(origin, slots);
        std::mem::swap(&mut self.taken, &mut self.given);
    }
}
