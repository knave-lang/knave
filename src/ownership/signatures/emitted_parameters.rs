use crate::types::{SingleInstantiations, Type, TypedDefinition, TypedProgram};

pub struct EmittedParameters<'p> {
    instantiations: &'p SingleInstantiations,
}

impl<'p> EmittedParameters<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            instantiations: &program.ownership.single_instantiations,
        }
    }

    pub fn of(&self, definition: &TypedDefinition) -> Option<Vec<Type>> {
        let parameters = definition.value.ty.parameters()?;
        let emitted = (parameters.iter()).map(|parameter| self.instantiations.pinned(parameter));
        Some(emitted.collect())
    }
}
