use crate::diagnostic::Diagnostic;
use crate::types::RustType;
use crate::types::declarations::EnumDefinition;

pub(in crate::types) struct CollectedEnum {
    pub(in crate::types) definition: EnumDefinition,
    pub(in crate::types) rust_type: Option<RustType>,
    pub(in crate::types) problems: Vec<Diagnostic>,
}

impl CollectedEnum {
    pub(in crate::types) fn new(
        definition: EnumDefinition,
        rust_type: Option<RustType>,
        problems: Vec<Diagnostic>,
    ) -> Self {
        Self {
            definition,
            rust_type,
            problems,
        }
    }
}
