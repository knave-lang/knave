use super::{GrowingCall, GrowingCycle, Implementations, InstantiationStep};
use crate::types::display::TypeDisplay;
use crate::types::spelled_apart::SpelledApart;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

pub(super) struct CycleDescription<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> CycleDescription<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(super) fn growing_call(&self, cycle: &GrowingCycle<'_>) -> GrowingCall {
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
        TypeDisplay::new(&self.program.bindings, &self.program.generics)
            .with_projections(self.program.declarations.traits().table().projections())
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
