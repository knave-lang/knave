use super::closure_results::ClosureResults;
use super::move_report::MoveReport;
use super::moves::MoveChecker;
use super::owned_functions::OwnedFunctions;
use super::stored_definitions::StoredDefinitions;
use super::undivided_values::UndividedValues;
use crate::types::{TypedDefinition, TypedExprKind};

pub struct DefinitionMoves<'a> {
    pub stored: &'a StoredDefinitions,
    pub results: ClosureResults<'a>,
    pub undivided: &'a UndividedValues<'a>,
    pub owned: &'a OwnedFunctions<'a>,
}

impl DefinitionMoves<'_> {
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
