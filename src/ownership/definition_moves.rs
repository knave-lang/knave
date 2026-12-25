use super::closure_results::ClosureResults;
use super::move_report::MoveReport;
use super::moves::MoveChecker;
use super::owned_functions::OwnedFunctions;
use super::stored_definitions::StoredDefinitions;
use super::undivided_values::UndividedValues;
use crate::types::{TypedDefinition, TypedExprKind};

pub struct DefinitionMoves<'a> {
    stored: &'a StoredDefinitions,
    results: ClosureResults<'a>,
    undivided: &'a UndividedValues<'a>,
    owned: OwnedFunctions<'a>,
}

impl<'a> DefinitionMoves<'a> {
    pub fn new(
        stored: &'a StoredDefinitions,
        results: ClosureResults<'a>,
        undivided: &'a UndividedValues<'a>,
    ) -> Self {
        let ownership = &results.program().ownership;
        Self {
            stored,
            results,
            undivided,
            owned: OwnedFunctions::except(&ownership.stored_function_parameters),
        }
    }

    pub fn of(&self, definition: &TypedDefinition) -> MoveReport {
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => self
                .checker()
                .owning_functions(self.owned.passed_to(lambda))
                .check(definition.binding, lambda),
            _ if self.stored.contains(definition.binding) => {
                self.checker().check_value(&definition.value)
            }
            _ => MoveReport::default(),
        }
    }

    fn checker(&self) -> MoveChecker<'_> {
        MoveChecker::new(self.stored, self.results, self.undivided)
    }
}
