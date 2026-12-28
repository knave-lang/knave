use crate::core::{BindingId, ModuleId};
use crate::expand::Program;
use crate::types::definition_table::DefinitionTable;
use crate::types::fields::{FieldChanges, FieldReader};
use crate::types::function_uses::NamedUse;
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

    pub(super) fn sees(&self, owner: BindingId, field: &str, passed_by: &NamedUse) -> bool {
        let private = &self.typed.declarations.types().private_structs;
        let macros = self.macro_modules(passed_by).iter().copied();
        (self.enclosing_module(passed_by).into_iter().chain(macros))
            .any(|module| !private.hide_from(owner, field, Some(module)))
    }

    pub(super) fn changes_a_field(&self, reader: &FieldReader) -> bool {
        let definition = self.definitions.definition(reader.binding);
        definition.is_some_and(|definition| FieldChanges::new(reader).within(&definition.value))
    }

    fn enclosing_module(&self, passed_by: &NamedUse) -> Option<ModuleId> {
        let enclosing = self.definitions.entry(passed_by.enclosing)?;
        Some(enclosing.module)
    }

    fn macro_modules(&self, passed_by: &NamedUse) -> &[ModuleId] {
        let origins = &self.program.call_origins;
        (passed_by.used).map_or(&[], |used| {
            origins.modules_that_wrote(used, passed_by.named_at)
        })
    }
}
