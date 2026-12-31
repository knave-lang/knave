use rustc_hash::FxHashMap;

use super::checked_program::CheckedProgram;
use super::opaque_positions::OpaquePositions;
use super::program_end_sources::ProgramEndSources;
use crate::core::{BindingId, CoreModule};
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::types::owners::DestructorCheck;
use crate::types::passing::{CalledParameters, MethodReceivers, ParameterCallLabels};
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct ProgramEndChecks<'a> {
    sources: ProgramEndSources<'a>,
}

impl<'a> ProgramEndChecks<'a> {
    pub(in crate::types) fn new(sources: ProgramEndSources<'a>) -> Self {
        Self { sources }
    }

    pub(in crate::types) fn check(
        mut self,
        program: &Program,
        definitions: &FxHashMap<BindingId, TypedDefinition>,
    ) {
        self.label_parameter_calls(program);
        self.check_opaque_positions(&program.modules, definitions);
        self.check_destructors();
    }

    fn check_destructors(&mut self) {
        let sources = &self.sources;
        let check = DestructorCheck::new(sources.declarations, sources.bindings, &sources.display);
        let problems = check.problems();
        self.sources.diagnostics.extend(problems);
    }

    fn label_parameter_calls(&mut self, program: &Program) {
        if self.sources.label_requests.is_empty() {
            return;
        }
        let requests = std::mem::take(self.sources.label_requests);
        let diagnostics = std::mem::take(self.sources.diagnostics);
        let calls = CalledParameters::new(program, self.sources.bindings);
        let labels = ParameterCallLabels::new(calls);
        let labeled = diagnostics.map(|diagnostic| labels.label(&requests, diagnostic));
        *self.sources.diagnostics = labeled;
    }

    fn check_opaque_positions(
        &mut self,
        modules: &[CoreModule],
        definitions: &FxHashMap<BindingId, TypedDefinition>,
    ) {
        let unnameable = self.opaque_positions(modules, definitions).unnameable();
        let display = &self.sources.display;
        let diagnostics: Diagnostics = unnameable
            .iter()
            .map(|unnameable| unnameable.diagnostic(display))
            .collect();
        self.sources.records.unnameable_types.extend(diagnostics);
    }

    fn opaque_positions<'c>(
        &'c self,
        modules: &'c [CoreModule],
        definitions: &'c FxHashMap<BindingId, TypedDefinition>,
    ) -> OpaquePositions<'c> {
        let records = &*self.sources.records;
        let checked = CheckedProgram {
            modules,
            definitions,
            closures: &records.closure_types,
        };
        let receivers = MethodReceivers::new(&records.templates.borrows);
        OpaquePositions::new(self.sources.declarations.types(), receivers, checked)
    }
}
