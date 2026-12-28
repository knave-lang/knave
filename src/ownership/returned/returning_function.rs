use crate::types::{TypedDefinition, TypedLambda};

#[derive(Clone, Copy, PartialEq)]
pub enum FunctionForm {
    OneTypeDefinition,
    GenericDefinition,
    Closure,
}

#[derive(Clone, Copy)]
pub struct ReturningFunction<'p> {
    pub lambda: &'p TypedLambda,
    pub form: FunctionForm,
}

impl<'p> ReturningFunction<'p> {
    pub fn closure(lambda: &'p TypedLambda) -> Self {
        let form = FunctionForm::Closure;
        Self { lambda, form }
    }

    pub fn of_definition(definition: &'p TypedDefinition) -> Option<Self> {
        let (_, lambda) = definition.with_lambda()?;
        let form = if definition.scheme.params.is_empty() {
            FunctionForm::OneTypeDefinition
        } else {
            FunctionForm::GenericDefinition
        };
        Some(Self { lambda, form })
    }
}
