use crate::core::{BindingId, ModuleId};
use crate::types::constants::{ConstantAnswers, ConstantDefinitions};
use crate::types::{DefinitionEntry, DefinitionTable, TypedDefinition, TypedExpr, TypedProgram};

pub struct PlannedDefinitions<'p> {
    program: &'p TypedProgram,
    table: DefinitionTable<'p>,
    constant_answers: ConstantAnswers,
}

impl<'p> PlannedDefinitions<'p> {
    pub fn new(program: &'p TypedProgram, table: DefinitionTable<'p>) -> Self {
        Self {
            program,
            table,
            constant_answers: ConstantAnswers::default(),
        }
    }

    pub fn table(&self) -> &DefinitionTable<'p> {
        &self.table
    }

    pub fn entry(&self, binding: BindingId) -> Option<DefinitionEntry<'p>> {
        self.table.entry(binding)
    }

    pub fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.table.definition(binding)
    }

    pub fn of_bodies(
        &self,
        bodies: Vec<(ModuleId, BindingId)>,
    ) -> Vec<(ModuleId, &'p TypedDefinition)> {
        (bodies.into_iter())
            .filter_map(|(module, body)| Some((module, self.definition(body)?)))
            .collect()
    }

    pub fn is_const_evaluable(&self, value: &TypedExpr) -> bool {
        ConstantDefinitions::new(self.program, &self.table, &self.constant_answers)
            .is_const_evaluable(value)
    }
}
