use super::parameters_by_copy::ParametersByCopy;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::signatures::{EmittedParameters, HiddenResults};
use crate::types::{
    DefinitionTable, Pipelines, ResultRegions, Type, TypedBinder, TypedDefinition, TypedProgram,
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

    pub fn of(&self, definition: &TypedDefinition) -> KeptByResult {
        let Some(parameters) = self.parameters_of_an_opaque_result(definition) else {
            return KeptByResult::default();
        };
        let capturable = self.capturable_parameters(definition, parameters);
        let mut values = self.captured_values(&capturable);
        let borrows = self.lendable_borrows(definition, parameters);
        if self.pipelines.has_an_impl_parameter(&capturable) {
            values.extend(borrows);
            return KeptByResult::of_values(values);
        }
        KeptByResult::Arguments {
            values,
            borrows: self.lent_to_the_result(definition, borrows),
        }
    }

    fn parameters_of_an_opaque_result<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Option<&'d [Type]> {
        HiddenResults::new(self.program, self.definitions).hidden_by(definition)?;
        definition.value.ty.parameters()
    }

    fn capturable_parameters(
        &self,
        definition: &TypedDefinition,
        parameters: &[Type],
    ) -> Vec<Type> {
        if self.captures_a_stored_borrow(definition) {
            parameters.to_vec()
        } else {
            EmittedParameters::new(self.program)
                .of(definition)
                .unwrap_or_default()
        }
    }

    fn captures_a_stored_borrow(&self, definition: &TypedDefinition) -> bool {
        definition.value.lambda_value().is_some_and(|lambda| {
            (lambda.params.iter())
                .any(|parameter| self.changes(parameter) && self.refers_to_a_borrow(parameter))
        })
    }

    fn refers_to_a_borrow(&self, parameter: &TypedBinder) -> bool {
        let instantiations = &self.program.ownership.single_instantiations;
        let emitted = instantiations.pinned(&parameter.ty);
        self.program.type_holds_borrow(emitted.referent())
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
