use crate::core::ModuleId;
use crate::types::typed::TypedDefinition;

#[derive(Clone, Copy)]
pub struct DefinitionEntry<'p> {
    pub definition: &'p TypedDefinition,
    pub module: ModuleId,
}
