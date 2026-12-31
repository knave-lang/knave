use super::passed_struct::PassedStruct;
use crate::core::{BindingId, FieldLabel, ModuleId};
use crate::expand::Program;
use crate::types::instantiation::StructPassage;
use crate::types::program::DefinitionTable;
use crate::types::typed::TypedProgram;

pub(in crate::types::fields::settlement) struct PassingCode<'p> {
    program: &'p Program,
    typed: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> PassingCode<'p> {
    pub(in crate::types::fields::settlement) fn new(
        program: &'p Program,
        typed: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
    ) -> Self {
        Self {
            program,
            typed,
            definitions,
        }
    }

    pub(in crate::types::fields::settlement) fn sees(
        &self,
        passed: &PassedStruct,
        field: &str,
    ) -> bool {
        let passed_by = &passed.passed_by;
        let private = &self.typed.declarations.types().private_structs;
        let macros = self.macro_modules(passed_by).iter().copied();
        (self.enclosing_module(passed_by).into_iter().chain(macros))
            .any(|module| !private.hide_from(passed.owner, field, Some(module)))
    }

    pub(in crate::types::fields::settlement) fn hides(
        &self,
        owner: BindingId,
        label: &FieldLabel,
    ) -> bool {
        let private = &self.typed.declarations.types().private_structs;
        private.hide(owner, label)
    }

    fn enclosing_module(&self, passed_by: &StructPassage) -> Option<ModuleId> {
        let enclosing = self.definitions.entry(passed_by.enclosing)?;
        Some(enclosing.module)
    }

    fn macro_modules(&self, passed_by: &StructPassage) -> &[ModuleId] {
        let writers = &self.program.macro_calls.form_writers;
        writers.modules_behind(passed_by.passing_expansion)
    }
}
