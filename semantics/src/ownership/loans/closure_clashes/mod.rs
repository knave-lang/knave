mod early_ends;
mod named_closures;
mod passed_functions;
mod plain_forms;
mod straight_path;

use rustc_hash::FxHashSet;

use self::passed_functions::PassedFunctions;
use self::plain_forms::PlainForms;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{DefinitionTable, ProgramDefinitions, TypedDefinition, TypedProgram};

pub struct ClosureClashes<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    forms: PlainForms<'p>,
}

impl<'p> ClosureClashes<'p> {
    pub fn in_program(program: &'p TypedProgram) -> Diagnostics {
        let makers: FxHashSet<BindingId> = (program.closure_types.iter())
            .map(|closure| closure.definition)
            .collect();
        if makers.is_empty() {
            return Diagnostics::default();
        }
        let unreached = &program.ownership.reach.unreached;
        let clashes = ClosureClashes {
            program,
            definitions: DefinitionTable::of(program),
            forms: PlainForms::new(program),
        };
        ProgramDefinitions::new(program)
            .judged_of_user()
            .filter(|definition| makers.contains(&definition.binding))
            .filter(|definition| !unreached.include(definition.binding))
            .flat_map(|definition| clashes.in_definition(definition))
            .collect()
    }

    fn in_definition(&self, definition: &'p TypedDefinition) -> Vec<Diagnostic> {
        let Some((_, function)) = definition.with_lambda() else {
            return Vec::new();
        };
        let mut found = PassedFunctions::new(self.program, &self.definitions, function).found();
        if !found.is_empty() && !self.forms.include_block(&function.body) {
            found.clear();
        }
        found
    }
}
