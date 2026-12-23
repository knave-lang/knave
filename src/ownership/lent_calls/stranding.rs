use super::held_lends::HeldLends;
use super::kept_functions::KeptFunctions;
use super::lend_flows::LendFlows;
use super::lent_arguments::LentArguments;
use super::lent_fields::LentFields;
use super::lent_roots::LentRoots;
use super::settled_types::SettledTypes;
use super::stranded_result::StrandedResult;
use super::stranded_values::StrandedValues;
use crate::ownership::result_ties::ResultTies;
use crate::types::{DefinitionTable, TypedDefinition, TypedProgram};

pub struct Stranding<'r, 'p> {
    program: &'p TypedProgram,
    fields: &'r LentFields<'p>,
    definitions: DefinitionTable<'p>,
    ties: ResultTies<'p>,
    functions: KeptFunctions<'p>,
    settled: SettledTypes<'p>,
}

impl<'r, 'p> Stranding<'r, 'p> {
    pub fn new(program: &'p TypedProgram, fields: &'r LentFields<'p>) -> Self {
        Self {
            program,
            fields,
            definitions: DefinitionTable::of(program),
            ties: ResultTies::new(program),
            functions: KeptFunctions::new(program),
            settled: SettledTypes::new(program),
        }
    }

    pub fn within(&self, definition: &'p TypedDefinition) -> HeldLends<'p> {
        let Some(lambda) = definition.value.lambda_value() else {
            return HeldLends::default();
        };
        let lent = LentArguments::within(definition, &self.definitions, self.fields);
        if !lent.are_passed_in(&definition.value) {
            return HeldLends::default();
        }
        let flows = LendFlows::within(lambda, &lent, &self.ties);
        let values = StrandedValues {
            lent: &lent,
            flows: &flows,
            ties: &self.ties,
            functions: &self.functions,
            settled: &self.settled,
        };
        let result = StrandedResult {
            program: self.program,
            settled: &self.settled,
            fields: self.fields,
            roots: LentRoots::within(definition, &self.ties),
        };
        values
            .within(lambda)
            .merged(result.of(definition, lambda, &flows))
    }
}
