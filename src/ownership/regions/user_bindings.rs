use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub(super) struct UserBindings<'p> {
    program: &'p TypedProgram,
}

impl<'p> UserBindings<'p> {
    pub(super) fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn contain(&self, binding: BindingId) -> bool {
        let defining = self.program.bindings.get(binding).kind().defining_module();
        (self.program.modules.iter())
            .find(|module| Some(module.id) == defining)
            .is_none_or(|module| !ModuleSources::is_prelude(&module.path))
    }
}
