use super::passage_search::PassageSearch;
use super::passage_sources::PassageSources;
use super::passing_code::PassingCode;
use super::private_read_verdict::PrivateReadVerdict;
use super::read_judge::ReadJudge;
use super::read_passages::ReadPassages;
use crate::expand::Program;
use crate::types::definition_table::DefinitionTable;
use crate::types::fields::PossiblyPrivateRead;
use crate::types::graph::DefinitionGraph;
use crate::types::pinning::InstantiationReport;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

pub(in crate::types) struct PossiblyPrivateReadCheck<'p> {
    program: &'p Program,
    graph: &'p DefinitionGraph<'p>,
    typed: &'p TypedProgram,
}

impl<'p> PossiblyPrivateReadCheck<'p> {
    pub(in crate::types) fn new(
        program: &'p Program,
        graph: &'p DefinitionGraph<'p>,
        typed: &'p TypedProgram,
    ) -> Self {
        Self {
            program,
            graph,
            typed,
        }
    }

    pub(in crate::types) fn verdict_after(&self, known: PrivateReadVerdict) -> PrivateReadVerdict {
        let possibly_private = &self.typed.pending_checks.possibly_private_reads;
        if possibly_private.is_empty() {
            return known;
        }
        let definitions = DefinitionTable::of(self.typed);
        let passages = self.passages_to_owners_of(possibly_private);
        let code = PassingCode::new(self.program, self.typed, &definitions);
        ReadJudge::new(code, &definitions, passages).verdict_after(known, possibly_private)
    }

    fn passages_to_owners_of(&self, reads: &[PossiblyPrivateRead]) -> ReadPassages {
        let report = InstantiationReport::of(self.program, self.graph, self.typed);
        let parameters = reads.iter().filter_map(|read| match read.owner() {
            Type::Generic(parameter) => Some(*parameter),
            _ => None,
        });
        PassageSearch::new(PassageSources::new(self.typed, &report)).reaching(parameters)
    }
}
