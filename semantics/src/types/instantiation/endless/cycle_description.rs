use super::{GrowingCall, GrowingCycle};
use crate::types::instantiation::{Implementations, InstantiationStep};
use crate::types::ty::{SpelledApart, Type, TypeDisplay};
use crate::types::typed::TypedProgram;

pub(in crate::types::instantiation) struct CycleDescription<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> CycleDescription<'p> {
    pub(in crate::types::instantiation) fn new(
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
    ) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(in crate::types::instantiation) fn growing_call(
        &self,
        cycle: &GrowingCycle<'_>,
    ) -> GrowingCall {
        let grown = cycle.grown_argument();
        let [first, second] = cycle.rounds();
        let (first_type, second_type) = SpelledApart::new(self.display()).pair(
            &self.used_type(first, grown),
            &self.used_type(second, grown),
        );
        GrowingCall {
            subject: self.subject(first),
            types: [first_type, second_type],
            site: cycle.growing_site(),
            returning_site: cycle.returning_site(),
            grows_by_references: cycle.grows_by_references(),
        }
    }

    fn subject(&self, step: &InstantiationStep) -> String {
        let definition = step.instance.definition();
        let implementation = self.implementations.implementing(definition);
        let named = implementation.map_or(definition, |found| found.trait_binding);
        self.program.bindings.get(named).name().to_string()
    }

    fn display(&self) -> TypeDisplay<'p> {
        let program = self.program;
        TypeDisplay::of_declarations(&program.bindings, &program.generics, &program.declarations)
    }

    fn used_type(&self, step: &InstantiationStep, grown: usize) -> Type {
        let definition = step.instance.definition();
        match self.implementations.implementing(definition) {
            Some(implementation) => {
                let replacements = step.instance.replacements(&implementation.params);
                implementation.implementor.substitute(&replacements)
            }
            None => step.instance.arguments()[grown].clone(),
        }
    }
}
