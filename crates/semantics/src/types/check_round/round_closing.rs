use rustc_hash::FxHashMap;

use super::round_closing_sources::RoundClosingSources;
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::dependency_graph::DependencyGraph;
use crate::types::fixed_types::FixedTypes;
use crate::types::open_round_end::OpenRoundEnd;
use crate::types::program_end_checks::ProgramEndChecks;
use crate::types::round_errors::RoundErrors;
use crate::types::shared_definitions::SharedDefinitions;
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct RoundClosing<'a> {
    sources: RoundClosingSources<'a>,
    program: &'a Program,
    dependencies: &'a DependencyGraph,
}

impl<'a> RoundClosing<'a> {
    pub(in crate::types) fn new(
        sources: RoundClosingSources<'a>,
        program: &'a Program,
        dependencies: &'a DependencyGraph,
    ) -> Self {
        Self {
            sources,
            program,
            dependencies,
        }
    }

    pub(in crate::types) fn close(
        mut self,
        failed_copies: &[BindingId],
        definitions: &mut FxHashMap<BindingId, TypedDefinition>,
    ) -> OpenRoundEnd {
        let open = self.end_annotations(failed_copies);
        self.rewrite_fixed(&open, definitions);
        ProgramEndChecks::new(self.sources.program_end).check(self.program, definitions);
        open
    }

    fn end_annotations(&mut self, failed_copies: &[BindingId]) -> OpenRoundEnd {
        let errors = (self.errors()).map(|errors| errors.including(failed_copies));
        let unifier = self.sources.unifier;
        (self.sources.open_annotations).end_round(unifier, errors.as_ref())
    }

    fn errors(&self) -> Option<RoundErrors<'a>> {
        let shared = SharedDefinitions::new(self.sources.schemes, self.dependencies);
        RoundErrors::of(self.sources.program_end.diagnostics, self.program, shared)
    }

    fn rewrite_fixed(
        &mut self,
        open: &OpenRoundEnd,
        definitions: &mut FxHashMap<BindingId, TypedDefinition>,
    ) {
        let program_end = &mut self.sources.program_end;
        let fixed = FixedTypes::new(self.sources.unifier, program_end.declarations);
        fixed.rewrite_fixed(open, definitions, program_end.records);
    }
}
