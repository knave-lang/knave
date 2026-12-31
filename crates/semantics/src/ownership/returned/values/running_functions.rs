use super::running_callees::RunningCallees;
use super::running_definitions::RunningDefinitions;
use crate::ownership::block_calls::TraitMethodCallee;
use crate::types::{DefinitionTable, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub struct RunningFunctions<'p> {
    program: &'p TypedProgram,
    definitions: RunningDefinitions<'p>,
}

impl<'p> RunningFunctions<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions: RunningDefinitions::new(definitions),
        }
    }
}

impl RunningCallees for RunningFunctions<'_> {
    fn include(&self, callee: &TypedExpr) -> bool {
        self.definitions.include(callee)
            || matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            || TraitMethodCallee::method(self.program, callee).is_some()
    }
}
