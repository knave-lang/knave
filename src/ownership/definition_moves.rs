use super::bound_closure_kinds::BoundClosureKinds;
use super::closure_results::ClosureResults;
use super::move_report::MoveReport;
use super::move_rules::MoveRules;
use super::moved_captures::MovedCaptures;
use super::moved_values::MovedValues;
use super::moves::MoveChecker;
use super::owned_bindings::OwnedBindings;
use super::owned_functions::OwnedFunctions;
use super::owner_walk::StandingProblems;
use crate::types::{
    CopyRules, ProgramDefinitions, ReadUsage, TypedDefinition, TypedExpr, TypedExprKind,
};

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
            _ if self.rules.stored_definitions.contains(definition.binding) => self
                .checker(owned)
                .check_value(&definition.value, ReadUsage::Move),
            _ => MoveReport::default(),
        }
    }

    pub(super) fn moved_by(
        &self,
        value: &TypedExpr,
        usage: ReadUsage,
        enclosing: Option<&TypedExpr>,
    ) -> MovedValues {
        let mut closures = BoundClosureKinds::new(OwnedBindings::new(self.results));
        if let Some(enclosing) = enclosing {
            self.record_locals(enclosing, &mut closures);
        }
        MoveChecker::new(&self.rules, closures)
            .check_value(value, usage)
            .moved
    }

    fn record_locals(&self, enclosing: &TypedExpr, closures: &mut BoundClosureKinds) {
        let program = self.results.program();
        let copy = CopyRules::new(&program.declarations, &program.generics);
        for (local, value) in enclosing.let_bindings() {
            let captures = MovedCaptures::new(&copy, &self.rules.undivided);
            closures.record(local.binding, value, captures);
        }
    }

    fn checker<'c>(&'c self, owned: OwnedBindings<'c>) -> MoveChecker<'c> {
        MoveChecker::new(&self.rules, BoundClosureKinds::new(owned))
    }
}
