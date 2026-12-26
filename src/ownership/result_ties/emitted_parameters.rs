use crate::types::{SingleInstantiations, Type, TypedBinder, TypedDefinition, TypedProgram};

pub(super) struct EmittedParameters<'p> {
    program: &'p TypedProgram,
}

impl<'p> EmittedParameters<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn of(&self, definition: &TypedDefinition, parameters: &[Type]) -> Vec<Type> {
        if self.may_store_a_borrow(definition) {
            return parameters.to_vec();
        }
        parameters
            .iter()
            .map(|parameter| self.instantiations().pinned(parameter))
            .collect()
    }

    fn may_store_a_borrow(&self, definition: &TypedDefinition) -> bool {
        definition.value.lambda_value().is_some_and(|lambda| {
            (lambda.params.iter())
                .any(|parameter| self.changes(parameter) && self.refers_to_a_borrow(parameter))
        })
    }

    fn changes(&self, parameter: &TypedBinder) -> bool {
        (self.program.ownership.parameter_modes).changes(parameter.binding)
    }

    fn refers_to_a_borrow(&self, parameter: &TypedBinder) -> bool {
        let pinned = self.instantiations().pinned(&parameter.ty);
        self.program.type_holds_borrow(pinned.referent())
    }

    fn instantiations(&self) -> &'p SingleInstantiations {
        &self.program.ownership.single_instantiations
    }
}
