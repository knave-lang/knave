use crate::core::{BindingArena, BindingId};
use crate::types::{PlacedCopies, TypedProgram};

pub struct WrittenFunctions<'p> {
    bindings: &'p BindingArena,
    copies: &'p PlacedCopies,
}

impl<'p> WrittenFunctions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            bindings: &program.bindings,
            copies: program.ownership.field_copies.placed(),
        }
    }

    pub fn name(&self, function: BindingId) -> Option<&'p str> {
        let function = self.copies.reader_or_itself(function);
        let written = !self.bindings.origins().of(function).is_introduced();
        written.then(|| self.bindings.get(function).name())
    }
}
