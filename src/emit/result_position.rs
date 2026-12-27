use super::type_position::TypePosition;
use crate::ownership::SharedLifetimes;
use crate::types::{ResultRegions, Type, TypedDefinition, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct ResultPosition<'a> {
    program: &'a TypedProgram,
}

impl<'a> ResultPosition<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn of_definition(
        &self,
        definition: &TypedDefinition,
        lifetime: Option<&str>,
    ) -> TypePosition {
        self.of_lending(self.lending_parameters(definition), lifetime)
    }

    fn lending_parameters<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> impl Iterator<Item = &'d Type> {
        let parameters = definition.value.ty.parameters().unwrap_or_default();
        (definition.value.lambda_value().into_iter())
            .flat_map(|lambda| {
                ResultRegions::of(&self.program.ownership.regions, lambda).lending_positions()
            })
            .filter_map(|position| parameters.get(position))
    }

    pub(super) fn of_lending<'t>(
        &self,
        parameters: impl IntoIterator<Item = &'t Type>,
        lifetime: Option<&str>,
    ) -> TypePosition {
        let holds_borrow = |parameter| self.program.type_holds_borrow(parameter);
        if lifetime.is_some() || parameters.into_iter().any(holds_borrow) {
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
        (holds_functions && self.names_a_lifetime(definition)).then_some(result.as_ref())
    }

    fn names_a_lifetime(&self, definition: &TypedDefinition) -> bool {
        self.of_definition(definition, None) == TypePosition::Signature
            || (definition.value.lambda_value()).is_some_and(|lambda| {
                SharedLifetimes::new(self.program).is_named_by_function(definition, lambda)
            })
    }
}
