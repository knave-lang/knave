use crate::types::{Type, TypeLifetimes, TypedDefinition, TypedLambda};

pub struct FunctionResult<'d> {
    definition: &'d TypedDefinition,
}

impl<'d> FunctionResult<'d> {
    pub fn of(definition: &'d TypedDefinition) -> Self {
        Self { definition }
    }

    pub fn tying(&self, lambda: &'d TypedLambda) -> Option<&'d Type> {
        (self.written()).or_else(|| lambda.body.tail().map(|tail| &tail.ty))
    }

    pub fn written(&self) -> Option<&'d Type> {
        let Type::Function(_, _, result) = &self.definition.value.ty else {
            return None;
        };
        TypeLifetimes::of(result)
            .names_written()
            .then_some(result.as_ref())
    }
}
