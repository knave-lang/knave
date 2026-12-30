use crate::core::BindingId;
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub struct DeclaredLifetimes<'p> {
    program: &'p TypedProgram,
}

impl<'p> DeclaredLifetimes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn count(&self, binding: BindingId) -> usize {
        let types = self.program.declarations.types();
        let written = (types.structs().get(binding).map(|found| &found.lifetimes))
            .or_else(|| types.enums().get(binding).map(|found| &found.lifetimes))
            .map_or(0, Vec::len);
        written.max(usize::from(self.program.has_lifetime_parameter(binding)))
    }
}
