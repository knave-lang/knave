use super::ExpectedPlaces;
use crate::emit::shared_functions::PartPlaces;
use crate::types::{GenericId, Scheme, Type, TypedArgument};

pub(super) struct DeclaredCall<'c> {
    generics: Vec<GenericId>,
    parameters: &'c [Type],
    result: &'c Type,
    arguments: &'c [TypedArgument],
}

impl<'c> DeclaredCall<'c> {
    pub(super) fn of(signature: &'c Scheme, arguments: &'c [TypedArgument]) -> Option<Self> {
        let Type::Function(_, parameters, result) = &signature.body else {
            return None;
        };
        Some(Self {
            generics: signature.params.iter().map(|param| param.id).collect(),
            parameters,
            result,
            arguments,
        })
    }

    pub(super) fn joins(&self, position: usize, of_result: &ExpectedPlaces) -> bool {
        let declared = &self.parameters[position];
        (self.generics.iter())
            .filter(|generic| declared.mentions(**generic))
            .any(|generic| {
                self.passes_a_function_beside(position, *generic)
                    || (self.result.mentions(*generic) && !of_result.are_unknown())
            })
    }

    fn passes_a_function_beside(&self, position: usize, generic: GenericId) -> bool {
        let mut passed = self.parameters.iter().zip(self.arguments).enumerate();
        passed.any(|(other, (declared, argument))| {
            other != position && declared.mentions(generic) && argument.value.ty.holds_function()
        })
    }

    pub(super) fn item_places(&self, position: usize) -> PartPlaces {
        let argument = &self.arguments[position].value;
        PartPlaces::between_items(&self.generics, &self.parameters[position], &argument.ty)
    }

    pub(super) fn part_places(&self, position: usize) -> PartPlaces {
        let argument = &self.arguments[position].value;
        PartPlaces::between(&self.generics, &self.parameters[position], &argument.ty)
    }
}
