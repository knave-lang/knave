use crate::core::{BindingId, ModuleId};
use crate::types::TypedProgram;

pub struct DeclaredTraits<'p> {
    program: &'p TypedProgram,
}

impl<'p> DeclaredTraits<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn is_defined_in(&self, trait_binding: BindingId, module: ModuleId) -> bool {
        let definitions = self.program.declarations.traits().definitions();
        (definitions.iter())
            .any(|definition| definition.binding == trait_binding && definition.module == module)
    }
}
