use super::emitted_crate::EmittedCrate;
use super::emitted_types::EmittedTypes;
use super::items::ItemEmitter;
use super::plan::EmitPlan;
use super::problems::EmitProblems;
use super::unsized_parameters::UnsizedParameters;
use crate::diagnostic::Diagnostics;
use crate::ownership::ReachSearch;
use crate::source::Span;
use crate::types::{DefinitionTable, Destructors, TypedProgram};

pub struct RustEmitter;

impl RustEmitter {
    #[inline(never)]
    pub fn emit(program: &TypedProgram, entry: Span) -> Result<EmittedCrate, Diagnostics> {
        if program.ownership.reach.main.is_none() {
            return Err(Diagnostics::from(EmitProblems::missing_main(entry)));
        }
        let definitions = DefinitionTable::of(program);
        let plan = EmitPlan::build(program, &program.ownership.reach, definitions)?;
        Self::emit_planned(program, &plan)
    }

    #[inline(never)]
    pub fn emit_library(program: &TypedProgram) -> Result<EmittedCrate, Diagnostics> {
        let definitions = DefinitionTable::of(program);
        let reach = ReachSearch::of_project_definitions(program, &definitions);
        Self::emit_planned(program, &EmitPlan::build(program, &reach, definitions)?)
    }

    fn emit_planned(program: &TypedProgram, plan: &EmitPlan) -> Result<EmittedCrate, Diagnostics> {
        let unsized_parameters = UnsizedParameters::of(program, plan);
        let destroyed = Destructors::new(program.declarations.traits()).types();
        let types = EmittedTypes::new(
            program.declarations.types(),
            &unsized_parameters,
            &destroyed,
        );
        let mut items = ItemEmitter::new(program, plan, types);
        let fragments = items.crate_fragments();
        let emission = items.emission();
        let names = Self::with_planned_names(items.names, plan);
        let problems: Diagnostics = items.problems.into_iter().collect();
        problems.into_result(EmittedCrate::written(&fragments, names, emission))
    }

    fn with_planned_names(
        mut names: Vec<(String, String)>,
        plan: &EmitPlan,
    ) -> Vec<(String, String)> {
        names.extend(
            plan.rust_names()
                .map(|(rust, user)| (rust.to_string(), user.to_string())),
        );
        names
    }
}
