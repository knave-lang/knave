use super::type_position::TypePosition;
use crate::ownership::SharedLifetimes;
use crate::types::{ResultRegions, Type, TypedDefinition, TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct ResultPosition<'a> {
    program: &'a TypedProgram,
}

impl<'a> ResultPosition<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn of_definition(&self, definition: &TypedDefinition) -> TypePosition {
        let shares_lifetime = (definition.value.lambda_value()).is_some_and(|lambda| {
            self.lends(lambda, &definition.value.ty)
                || SharedLifetimes::new(self.program).is_named_by_function(definition, lambda)
        });
        if shares_lifetime {
            TypePosition::Signature
        } else {
            TypePosition::StaticResult
        }
    }

    fn lends(&self, lambda: &TypedLambda, function: &Type) -> bool {
        let parameters = function.parameters().unwrap_or_default();
        (ResultRegions::of(&self.program.ownership.regions, lambda).lending_positions())
            .into_iter()
            .filter_map(|position| parameters.get(position))
            .any(|parameter| self.program.type_holds_borrow(parameter))
    }

    pub(super) fn of_method(&self, parameters: &[Type], lifetime: Option<&str>) -> TypePosition {
        let holds_borrow =
            (parameters.iter()).any(|parameter| self.program.type_holds_borrow(parameter));
        if holds_borrow || lifetime.is_some() {
            TypePosition::Signature
        } else {
            TypePosition::StaticResult
        }
    }

    pub(super) fn result_with_written_functions<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Option<&'d Type> {
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        let holds_functions = !matches!(**result, Type::Function(..)) && result.holds_function();
        (holds_functions && self.of_definition(definition) == TypePosition::Signature)
            .then_some(result.as_ref())
    }
}
