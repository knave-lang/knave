use super::{CheckRun, RunRules};
use crate::core::BindingId;
use crate::expand::Program;
use crate::types::program::DefinitionGraph;

pub struct BodyFailures<'p> {
    program: &'p Program,
}

impl<'p> BodyFailures<'p> {
    pub fn of(program: &'p Program) -> Self {
        Self { program }
    }

    pub fn among(&self, functions: &[BindingId]) -> Vec<BindingId> {
        let graph = DefinitionGraph::of(self.program);
        CheckRun::new(self.program, &graph, RunRules::default())
            .failing_alone(&functions.iter().copied().collect())
    }
}
