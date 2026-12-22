use crate::diagnostic::Diagnostic;
use crate::types::TypedDefinition;

pub struct DefinitionRefusals<'p> {
    pub definition: &'p TypedDefinition,
    pub diagnostics: Vec<Diagnostic>,
}
