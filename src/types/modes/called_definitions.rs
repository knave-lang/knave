use rustc_hash::FxHashMap;

use super::worklist::Worklist;
use crate::core::BindingId;
use crate::types::definition_table::DefinitionTable;
use crate::types::passing::PassedCall;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedProgram};

pub(in crate::types) struct CalledDefinitions<'p> {
    definitions: FxHashMap<BindingId, &'p TypedDefinition>,
}

impl<'p> CalledDefinitions<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        let definitions = ProgramDefinitions::new(program).iter();
        Self {
            definitions: definitions
                .map(|definition| (definition.binding, definition))
                .collect(),
        }
    }

    pub(in crate::types) fn reached_from(
        &self,
        callers: impl Iterator<Item = BindingId>,
    ) -> Vec<&'p TypedDefinition> {
        let mut unvisited = self.definitions.clone();
        let mut pending = Worklist::of(callers);
        let mut reached = Vec::new();
        while let Some(binding) = pending.pop() {
            if let Some(definition) = unvisited.remove(&binding) {
                pending.extend(Self::callees(&definition.value));
                reached.push(definition);
            }
        }
        reached
    }

    fn callees(expr: &TypedExpr) -> Vec<BindingId> {
        let called =
            PassedCall::of(expr).and_then(|call| DefinitionTable::called_global(call.callee));
        let nested = expr.children().into_iter().flat_map(Self::callees);
        called.into_iter().chain(nested).collect()
    }
}
