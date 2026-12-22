use crate::core::{BindingArena, BindingId};

pub struct WrittenFunctions<'p> {
    bindings: &'p BindingArena,
}

impl<'p> WrittenFunctions<'p> {
    pub fn new(bindings: &'p BindingArena) -> Self {
        Self { bindings }
    }

    pub fn name(&self, function: BindingId) -> Option<&'p str> {
        let written = !self.bindings.origin(function).is_introduced();
        written.then(|| self.bindings.get(function).name())
    }
}
