use crate::expansion::Expansion;
use crate::interpret::ExpansionCallbacks;
use crate::requests::{Handled, MacroApplication, ModuleLoading};
use crate::syntax::{Diagnostic, Form};

pub struct ExpansionCallbacksFacet<'h, 's> {
    expansion: &'h mut Expansion<'s>,
}

impl<'h, 's> ExpansionCallbacksFacet<'h, 's> {
    pub fn new(expansion: &'h mut Expansion<'s>) -> Self {
        Self { expansion }
    }
}

impl ExpansionCallbacks for ExpansionCallbacksFacet<'_, '_> {
    fn expand_call(&mut self, call: &Form) -> Result<Form, Diagnostic> {
        MacroApplication(call).handle(self.expansion)
    }

    fn require_module(&mut self, module: &str) -> Result<(), Diagnostic> {
        ModuleLoading(module).handle(self.expansion)
    }
}
