use super::closure_results::ClosureResults;
use super::move_report::MoveReport;
use super::move_rules::MoveRules;
use super::moves::MoveChecker;
use super::owned_bindings::OwnedBindings;
use super::owned_functions::OwnedFunctions;
use super::owner_walk::StandingProblems;
use crate::types::{ProgramDefinitions, TypedDefinition, TypedExprKind};

pub(super) struct DefinitionMoves<'a> {
    owned_functions: OwnedFunctions<'a>,
    results: ClosureResults<'a>,
    rules: MoveRules<'a>,
}

impl<'a> DefinitionMoves<'a> {
    pub(super) fn new(results: ClosureResults<'a>, rules: MoveRules<'a>) -> Self {
        let program = results.program();
        Self {
            owned_functions: OwnedFunctions::except(&program.ownership.stored_function_parameters),
            results,
            rules,
        }
    }

    pub(super) fn of_replaced_readers(
        &self,
    ) -> impl Iterator<Item = (&'a TypedDefinition, MoveReport)> {
        let program = self.results.program();
        let readers = program.ownership.field_copies.checked().readers();
        (ProgramDefinitions::new(program).iter())
            .filter(move |definition| readers.contains(&definition.binding))
            .map(|reader| (reader, self.check_replaced(reader)))
    }

    fn check_replaced(&self, reader: &TypedDefinition) -> MoveReport {
        let mut report = self.check(reader);
        if !report.problems.is_empty() {
            let program = self.results.program();
            let standing =
                StandingProblems::in_definition(program, reader, self.rules.moving_owners);
            (report.problems).retain(|problem| standing.include_use_of(problem.used));
        }
        report
    }

    pub(super) fn check(&self, definition: &TypedDefinition) -> MoveReport {
        let owned = OwnedBindings::new(self.results);
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => self
                .checker(owned.owning(self.owned_functions.passed_to(lambda)))
                .check(definition.binding, lambda),
            _ if self.rules.stored_definitions.contains(definition.binding) => {
                self.checker(owned).check_value(&definition.value)
            }
            _ => MoveReport::default(),
        }
    }

    fn checker<'c>(&'c self, owned: OwnedBindings<'c>) -> MoveChecker<'c> {
        MoveChecker::new(&self.rules, owned)
    }
}
