use super::running_callees::RunningCallees;
use crate::types::{DefinitionTable, TypedExpr};

#[derive(Clone, Copy)]
pub struct RunningDefinitions<'p> {
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> RunningDefinitions<'p> {
    pub fn new(definitions: &'p DefinitionTable<'p>) -> Self {
        Self { definitions }
    }
}

impl RunningCallees for RunningDefinitions<'_> {
    fn include(&self, callee: &TypedExpr) -> bool {
        (self.definitions.called_definition(callee))
            .is_some_and(|definition| definition.with_lambda().is_some())
    }
}
