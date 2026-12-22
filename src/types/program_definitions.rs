use super::typed::{TypedDefinition, TypedProgram};
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub struct ProgramDefinitions<'p> {
    program: &'p TypedProgram,
}

impl<'p> ProgramDefinitions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn iter(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        (self.program.modules.iter()).flat_map(|module| &module.definitions)
    }

    pub fn find(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.iter().find(|definition| definition.binding == binding)
    }
}
