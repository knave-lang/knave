use super::expectation::Expectation;
use super::expected_places::ExpectedPlaces;
use crate::emit::item_kind::ItemKind;
use crate::emit::plan::EmitPlan;
use crate::emit::struct_functions::OpaqueFunctions;
use crate::emit::type_position::TypePosition;
use crate::types::{Type, TypedDefinition, TypedExpr, TypedLambda, TypedProgram};

pub(super) struct ResultPlaces<'a> {
    plan: &'a EmitPlan<'a>,
    definition: &'a TypedDefinition,
    opaque_functions: OpaqueFunctions<'a>,
}

impl<'a> ResultPlaces<'a> {
    pub(super) fn new(
        (program, plan): (&'a TypedProgram, &'a EmitPlan<'a>),
        definition: &'a TypedDefinition,
    ) -> Self {
        Self {
            plan,
            definition,
            opaque_functions: OpaqueFunctions::within((program, plan), definition),
        }
    }

    pub(super) fn definition(&self) -> &'a TypedDefinition {
        self.definition
    }

    pub(super) fn of_definition(&mut self, result_position: TypePosition) -> ExpectedPlaces {
        let item = self.plan.item(self.definition.binding);
        if !item.is_some_and(|item| item.kind == ItemKind::Function) {
            return ExpectedPlaces::from(Expectation::Fixed);
        }
        let written = &self.definition.value.ty;
        let named = self.opaque_functions.named_type(written, result_position);
        match (written, &named) {
            (Type::Function(_, parameters, written), Type::Function(_, _, named)) => {
                ExpectedPlaces::of_emitted_result(written, named).in_part(parameters.len())
            }
            _ => ExpectedPlaces::unknown(),
        }
    }

    pub(super) fn of_body(
        &self,
        closure: &TypedExpr,
        lambda: &TypedLambda,
        expected: &ExpectedPlaces,
    ) -> ExpectedPlaces {
        (self.opaque_functions.returned_type_of(closure)).map_or_else(
            || expected.within(lambda.params.len()),
            ExpectedPlaces::from,
        )
    }
}
