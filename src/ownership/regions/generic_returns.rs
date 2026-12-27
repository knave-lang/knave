use crate::types::{GenericId, Type, TypedDefinition, TypedProgram};

pub(super) struct GenericReturns<'p> {
    program: &'p TypedProgram,
    definition: &'p TypedDefinition,
}

impl<'p> GenericReturns<'p> {
    pub(super) fn of(program: &'p TypedProgram, definition: &'p TypedDefinition) -> Self {
        Self {
            program,
            definition,
        }
    }

    pub(super) fn include(&self, parameter: &Type) -> bool {
        !parameter.is_concrete()
            && (self.returned_generics().into_iter()).any(|generic| parameter.mentions(generic))
    }

    fn returned_generics(&self) -> Vec<GenericId> {
        let Type::Function(_, parameters, result) = &self.definition.value.ty else {
            return Vec::new();
        };
        let generics = (self.definition.scheme.params.iter()).map(|generic| generic.id);
        let (mut returned, mut others): (Vec<GenericId>, Vec<GenericId>) =
            generics.partition(|generic| result.mentions(*generic));
        while let Some(position) =
            (others.iter()).position(|other| self.is_turned_into_any(*other, &returned, parameters))
        {
            returned.push(others.swap_remove(position));
        }
        returned
    }

    fn is_turned_into_any(
        &self,
        generic: GenericId,
        returned: &[GenericId],
        parameters: &[Type],
    ) -> bool {
        let turns = |ty: &Type| returned.iter().any(|result| ty.mentions(*result));
        (parameters.iter()).any(|parameter| {
            parameter.holds_function() && parameter.mentions(generic) && turns(parameter)
        }) || self.bound_arguments(generic).any(turns)
    }

    fn bound_arguments(&self, generic: GenericId) -> impl Iterator<Item = &'p Type> {
        (self.program.generics.get(&generic).into_iter())
            .flat_map(|parameter| &parameter.bounds)
            .filter_map(|bound| bound.argument.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use super::GenericReturns;
    use crate::types::{DefinitionTable, TypedDefinition};

    struct ReturnsFixture {
        checked: CheckedProgram,
    }

    impl ReturnsFixture {
        fn of(function: &str) -> Self {
            Self {
                checked: CheckedProgram::of(&format!(
                    "{function}
                     (defn main () (prn 1))"
                )),
            }
        }

        fn positions(&self) -> Vec<usize> {
            let program = self.checked.program();
            let definitions = DefinitionTable::of(program);
            let (definition, lambda) = definitions
                .definition(self.checked.binding("probe"))
                .and_then(TypedDefinition::with_lambda)
                .expect("`probe` is a function");
            let returns = GenericReturns::of(program, definition);
            (lambda.params.iter().enumerate())
                .filter(|(_, parameter)| returns.include(&parameter.ty))
                .map(|(position, _)| position)
                .collect()
        }
    }

    #[test]
    fn a_parameter_whose_type_stands_in_the_result_is_returned() {
        let returns = ReturnsFixture::of("(defn probe (left right) (prn left) (some right))");
        assert_eq!(returns.positions(), [1]);
    }

    #[test]
    fn a_parameter_that_a_function_parameter_turns_into_the_result_is_returned() {
        let returns = ReturnsFixture::of(
            "(defn probe (last first item other) (prn other) (last (first item)))",
        );
        assert_eq!(returns.positions(), [0, 1, 2]);
    }

    #[test]
    fn a_parameter_whose_bound_names_the_result_is_returned() {
        let returns = ReturnsFixture::of(
            "(deftrait container (type item) (first-item (fn ((ref self)) item)))
             (type probe (where ((owner (container item)) item) (fn ((ref owner) int) item)))
             (defn probe (owner count) (prn count) (first-item owner))",
        );
        assert_eq!(returns.positions(), [0]);
    }

    #[test]
    fn a_parameter_of_a_known_type_is_no_generic_return() {
        let returns = ReturnsFixture::of("(defn probe ((count int) item) (prn count) item)");
        assert_eq!(returns.positions(), [1]);
    }
}
