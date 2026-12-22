use super::{
    CycleDescription, DefinitionCycles, EndlessInstantiationProblems, GrowingCycle,
    Implementations, InstantiationSearch, RepeatedGrowth,
};
use crate::diagnostic::{Diagnostic, Diagnostics};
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
        let mut search = InstantiationSearch::from(entry, self.program, &self.implementations);
        let path = search.run()?;
        if !RepeatedGrowth::of(&path).is_shown() {
            return None;
        }
        let cycle = GrowingCycle::of(&path)?;
        let description = CycleDescription::new(self.program, &self.implementations);
        Some(EndlessInstantiationProblems::growing_call(
            &description.growing_call(&cycle)?,
        ))
    }
}
