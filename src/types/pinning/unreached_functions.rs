use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::InstantiationReport;
use crate::core::BindingId;
use crate::types::graph::DefinitionGraph;
use crate::types::typed::TypedProgram;

pub struct UnreachedFunctions<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    graph: &'r DefinitionGraph<'r>,
    found: OnceCell<FxHashSet<BindingId>>,
}

impl<'r> UnreachedFunctions<'r> {
    pub fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        graph: &'r DefinitionGraph<'r>,
    ) -> Self {
        Self {
            report,
            program,
            graph,
            found: OnceCell::new(),
        }
    }

    pub fn include(&self, function: BindingId) -> bool {
        let copies = self.program.ownership.field_copies.started();
        let unreached = self.found.get_or_init(|| self.find());
        unreached.contains(&copies.reader_of(function))
    }

    fn find(&self) -> FxHashSet<BindingId> {
        let roots: Vec<BindingId> = (self.graph.order())
            .filter(|definition| self.is_root(*definition))
            .chain(self.graph.reach().written_bodies().iter())
            .collect();
        let reached = self.graph.dependencies().reachable_from(&roots);
        (self.graph.order())
            .filter(|definition| !reached.contains(definition))
            .collect()
    }

    fn is_root(&self, definition: BindingId) -> bool {
        match self.program.entry_function {
            Some(entry) => definition == entry,
            None => !self.is_generic(definition),
        }
    }

    fn is_generic(&self, definition: BindingId) -> bool {
        let uses = self.report.uses_of(definition);
        uses.is_some_and(|uses| !uses.target().params().is_empty())
    }
}
