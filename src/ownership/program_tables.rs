use crate::types::owners::BuiltParts;
use crate::types::{DefinitionTable, TypedProgram};

#[derive(Clone, Copy)]
pub struct ProgramTables<'p> {
    pub program: &'p TypedProgram,
    pub definitions: &'p DefinitionTable<'p>,
    pub parts: &'p BuiltParts<'p>,
}
