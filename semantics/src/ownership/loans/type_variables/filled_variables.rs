use super::variable_ties::VariableTies;
use crate::ownership::subtree::Subtree;
use crate::types::{DefinitionTable, PassedCall, TemplateTies, TypedExpr, TypedProgram};

pub struct FilledVariables<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
}

impl<'p> FilledVariables<'p> {
    pub fn new(program: &'p TypedProgram, definitions: DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn tie_an_argument_in(&self, body: &[&TypedExpr]) -> bool {
        (body.iter())
            .flat_map(|step| Subtree::of(step))
            .filter_map(PassedCall::of)
            .any(|call| self.ties_of(call) != TemplateTies::default())
    }

    pub fn ties_of(&self, call: PassedCall<'_>) -> TemplateTies {
        (self.definitions.called_definition(call.callee))
            .filter(|definition| definition.with_lambda().is_some())
            .map_or_else(TemplateTies::default, |definition| {
                VariableTies::of(self.program, &definition.value.ty, &call.callee.ty)
            })
    }
}
