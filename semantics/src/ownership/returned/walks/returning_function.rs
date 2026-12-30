use crate::types::{Type, TypedDefinition, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub struct ReturningFunction<'p> {
    lambda: &'p TypedLambda,
    definition: Option<&'p TypedDefinition>,
}

impl<'p> ReturningFunction<'p> {
    pub fn closure(lambda: &'p TypedLambda) -> Self {
        Self {
            lambda,
            definition: None,
        }
    }

    pub fn of_definition(definition: &'p TypedDefinition) -> Option<Self> {
        let (_, lambda) = definition.with_lambda()?;
        Some(Self {
            lambda,
            definition: Some(definition),
        })
    }

    pub fn lambda(&self) -> &'p TypedLambda {
        self.lambda
    }

    pub fn result(&self) -> Option<&'p TypedExpr> {
        self.lambda.body.tail()
    }

    pub fn written_result(&self) -> Option<&'p Type> {
        self.definition?.scheme.body.function_result()
    }

    pub fn is_a_definition_of_one_type(&self) -> bool {
        (self.definition).is_some_and(|definition| definition.scheme.params.is_empty())
    }
}
