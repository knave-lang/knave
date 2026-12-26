use std::mem;

use super::read_back_definition::ReadBackDefinition;
use crate::core::CoreModule;
use crate::source::Span;

pub struct LintedModule<'p> {
    module: &'p CoreModule,
    definitions: Vec<ReadBackDefinition>,
}

impl<'p> LintedModule<'p> {
    pub fn new(module: &'p CoreModule, definitions: Vec<ReadBackDefinition>) -> Self {
        Self {
            module,
            definitions,
        }
    }

    pub fn module(&self) -> &'p CoreModule {
        self.module
    }

    pub fn span(&self) -> Span {
        self.module.first_form_or_file_start()
    }

    pub fn take_definitions(&mut self) -> Vec<ReadBackDefinition> {
        mem::take(&mut self.definitions)
    }
}
