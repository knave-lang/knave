use crate::diagnostic::Diagnostic;
use crate::types::StructDefinition;

pub(in crate::types) struct CollectedStruct {
    pub(in crate::types) definition: StructDefinition,
    pub(in crate::types) problem: Option<Diagnostic>,
}

impl CollectedStruct {
    pub(in crate::types) fn new(definition: StructDefinition, problem: Option<Diagnostic>) -> Self {
        Self {
            definition,
            problem,
        }
    }
}
