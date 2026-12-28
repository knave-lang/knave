use crate::core::{BindingId, ModuleId};
use crate::expand::Program;
use crate::types::definition_table::DefinitionTable;
use crate::types::fields::{FieldChanges, FieldReader};
use crate::types::function_uses::StructPassage;
use crate::types::typed::TypedProgram;

pub(super) struct PassingCode<'p> {
    program: &'p Program,
    typed: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
}

impl<'p> PassingCode<'p> {
    pub(super) fn new(program: &'p Program, typed: &'p TypedProgram) -> Self {
        Self {
            program,
            typed,
            definitions: DefinitionTable::of(typed),
        }
    }

    pub(super) fn sees(&self, owner: BindingId, field: &str, passed_by: &StructPassage) -> bool {
        let private = &self.typed.declarations.types().private_structs;
        let macros = self.macro_modules(passed_by).iter().copied();
        (self.enclosing_module(passed_by).into_iter().chain(macros))
            .any(|module| !private.hide_from(owner, field, Some(module)))
    }

    pub(super) fn changes_a_field(&self, reader: &FieldReader) -> bool {
        let definition = self.definitions.definition(reader.binding);
        definition.is_some_and(|definition| FieldChanges::new(reader).within(&definition.value))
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
