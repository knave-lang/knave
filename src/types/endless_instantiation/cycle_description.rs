use super::{GrowingCall, GrowingCycle, Implementations, InstantiationStep};
use crate::types::display::TypeDisplay;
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

    pub(super) fn growing_call(&self, cycle: &GrowingCycle<'_>) -> Option<GrowingCall> {
        let grown = cycle.grown_argument()?;
        let [first, second] = cycle.rounds();
        Some(GrowingCall {
            subject: self.subject(first),
            types: [self.used_type(first, grown), self.used_type(second, grown)],
            site: cycle.growing_site(),
            returning_site: cycle.returning_site(),
            grows_by_references: cycle.grows_by_references(),
        })
    }

    fn subject(&self, step: &InstantiationStep) -> String {
        let definition = step.instance.definition();
        let implementation = self.implementations.implementing(definition);
        let named = implementation.map_or(definition, |found| found.trait_binding);
        self.program.bindings.get(named).name().to_string()
    }

    fn used_type(&self, step: &InstantiationStep, grown: usize) -> String {
        let definition = step.instance.definition();
        let display = TypeDisplay::new(&self.program.bindings, &self.program.generics)
            .with_projections(self.program.declarations.traits().table().projections());
        match self.implementations.implementing(definition) {
            Some(implementation) => {
                let replacements = step.instance.replacements(&implementation.params);
                display.show(&implementation.implementor.substitute(&replacements))
            }
            None => display.show(&step.instance.arguments()[grown]),
        }
    }
}
