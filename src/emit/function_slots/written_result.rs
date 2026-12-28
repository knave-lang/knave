use crate::ownership::SharedLifetimes;
use crate::types::{Type, TypedDefinition, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct WrittenResult<'a> {
    program: &'a TypedProgram,
}

impl<'a> WrittenResult<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn with_functions<'d>(&self, definition: &'d TypedDefinition) -> Option<&'d Type> {
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        let holds_functions = !matches!(**result, Type::Function(..)) && result.holds_function();
        (holds_functions && self.is_tied(definition)).then_some(result.as_ref())
    }

    fn is_tied(&self, definition: &TypedDefinition) -> bool {
        (definition.value.lambda_value()).is_some_and(|lambda| {
            let lifetimes = SharedLifetimes::new(self.program);
            !lifetimes
                .result_tie_of_function(definition, lambda)
                .is_untied()
        })
    }
}
