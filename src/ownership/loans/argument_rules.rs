use super::argument_stores::{ArgumentStore, ArgumentStores};
use super::coerced_arguments::CoercedArguments;
use super::coerced_results::CoercedValue;
use crate::types::{DefinitionTable, PassedCall, TypedProgram};

pub struct ArgumentRules<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> ArgumentRules<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn stores_of(&self, call: PassedCall<'_>) -> Vec<ArgumentStore> {
        ArgumentStores::new(self.program, self.definitions).of_call(call)
    }

    pub fn coerced_by<'e>(&self, call: PassedCall<'e>) -> Vec<CoercedValue<'e>> {
        CoercedArguments::new(self.definitions).taken_by(call)
    }
}
