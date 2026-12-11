use super::definition_table::DefinitionTable;
use super::program_definitions::ProgramDefinitions;
use super::typed::TypedDefinition;
use crate::core::BindingId;

pub trait DefinitionLookup<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition>;
}

impl<'p> DefinitionLookup<'p> for DefinitionTable<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        DefinitionTable::definition(self, binding)
    }
}

impl<'p> DefinitionLookup<'p> for ProgramDefinitions<'p> {
    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.find(binding)
    }
}
