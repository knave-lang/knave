use super::emitted_parameters::EmittedParameters;
use super::parameters_by_copy::ParametersByCopy;
use crate::ownership::kept_by_result::KeptByResult;
use crate::types::{
    DefinitionTable, Pipelines, ResultRegions, Type, TypedBinder, TypedDefinition, TypedExpr,
    TypedProgram,
};

pub struct KeptArguments<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    pipelines: Pipelines<'a>,
}

impl<'a> KeptArguments<'a> {
    pub fn new(program: &'a TypedProgram, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            program,
            definitions,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
        }
    }

    pub fn of(&self, callee: &TypedExpr) -> KeptByResult {
        let Some((definition, parameters)) = self.maker_of_an_opaque_result(callee) else {
            return KeptByResult::default();
        };
        let emitted = EmittedParameters::new(self.program).of(definition, parameters);
        let mut values = self.captured_values(&emitted);
        let borrows = self.lendable_borrows(definition, parameters);
        if self.pipelines.has_an_impl_parameter(&emitted) {
            values.extend(borrows);
            return KeptByResult::of_values(values);
        }
        KeptByResult::Arguments {
            values,
            borrows: self.lent_to_the_result(definition, borrows),
        }
    }

    fn maker_of_an_opaque_result(
        &self,
        callee: &TypedExpr,
    ) -> Option<(&'a TypedDefinition, &'a [Type])> {
        let definition = self.definitions.called_definition(callee)?;
        let Type::Function(_, parameters, result) = &definition.value.ty else {
            return None;
        };
        (self.pipelines.may_hold_a_closure(result)).then_some((definition, parameters.as_slice()))
    }

    fn captured_values(&self, parameters: &[Type]) -> Vec<usize> {
        parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                self.pipelines.may_hold_a_closure(parameter)
                    || matches!(parameter, Type::Generic(_))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn lendable_borrows(&self, definition: &TypedDefinition, parameters: &[Type]) -> Vec<usize> {
        let by_copy = ParametersByCopy::new(self.program);
        let binders = definition.value.lambda_value().map(|lambda| &lambda.params);
        (0..parameters.len())
            .filter(|position| {
                binders.is_none_or(|binders| {
                    let binder = &binders[*position];
                    !self.infers_a_change_of(binder) && !by_copy.include(binder)
                })
            })
            .collect()
    }

    fn infers_a_change_of(&self, parameter: &TypedBinder) -> bool {
        !parameter.annotated && self.changes(parameter)
    }

    fn lent_to_the_result(&self, definition: &TypedDefinition, borrows: Vec<usize>) -> Vec<usize> {
        let Some(lambda) = definition.value.lambda_value() else {
            return Vec::new();
        };
        let regions = &self.program.ownership.regions;
        let lending = ResultRegions::of(regions, lambda).lending_positions();
        borrows
            .into_iter()
            .filter(|position| {
                lending.contains(position) && !self.changes(&lambda.params[*position])
            })
            .collect()
    }

    fn changes(&self, parameter: &TypedBinder) -> bool {
        (self.program.ownership.parameter_modes).changes(parameter.binding)
    }
}
