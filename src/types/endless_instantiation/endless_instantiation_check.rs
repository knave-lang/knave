use super::{
    DefinitionCycles, EmittedTypes, EndlessInstantiationProblems, GrowingCall, GrowingCycle,
    Implementations, InstantiationSearch, InstantiationStep, NeededInstances, RepeatedGrowth,
};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::display::TypeDisplay;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::TypedProgram;

pub struct EndlessInstantiationCheck<'p> {
    program: &'p TypedProgram,
    implementations: Implementations<'p>,
}

impl<'p> EndlessInstantiationCheck<'p> {
    pub fn check(program: TypedProgram) -> Result<TypedProgram, Diagnostics> {
        let Some(problem) = Self::problem_in(&program) else {
            return Ok(program);
        };
        let mut diagnostics = Diagnostics::from(problem);
        diagnostics.extend(program.warnings);
        Err(diagnostics)
    }

    fn problem_in(program: &TypedProgram) -> Option<Diagnostic> {
        let mut impls = program.declarations.traits().impls().iter();
        if impls.all(|implementation| implementation.params.is_empty()) {
            return None;
        }
        let check = EndlessInstantiationCheck::new(program);
        if DefinitionCycles::new(program, &check.implementations).are_reached_from_a_generic_impl()
        {
            check.problem()
        } else {
            None
        }
    }

    fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            implementations: Implementations::new(program),
        }
    }

    fn problem(&self) -> Option<Diagnostic> {
        let entry = ProgramDefinitions::new(self.program).find(self.program.entry_function?)?;
        let mut search = InstantiationSearch::from(
            entry,
            NeededInstances::new(self.program, &self.implementations),
            EmittedTypes::new(self.program, &self.implementations),
        );
        let path = search.run()?;
        if !RepeatedGrowth::of(&path).is_shown() {
            return None;
        }
        let cycle = GrowingCycle::of(&path)?;
        Some(EndlessInstantiationProblems::growing_call(
            &self.growing_call(&cycle)?,
        ))
    }

    fn growing_call(&self, cycle: &GrowingCycle<'_>) -> Option<GrowingCall> {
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
        let arguments = step.instance.arguments();
        let definition = step.instance.definition();
        let display = TypeDisplay::new(&self.program.bindings, &self.program.generics)
            .with_projections(self.program.declarations.traits().table().projections());
        match self.implementations.implementing(definition) {
            Some(implementation) => {
                let params = implementation.params.iter().map(|param| param.id);
                let replacements = params.zip(arguments.iter().cloned()).collect();
                display.show(&implementation.implementor.substitute(&replacements))
            }
            None => display.show(&arguments[grown]),
        }
    }
}
