use super::closure_results::ClosureResults;
use super::move_problem::MoveProblem;
use super::move_report::MoveReport;
use super::moves::MoveChecker;
use super::owned_bindings::OwnedBindings;
use super::owned_functions::OwnedFunctions;
use super::stored_definitions::StoredDefinitions;
use super::undivided_values::UndividedValues;
use crate::types::{InferredCopies, TypedDefinition, TypedExprKind, TypedProgram};

pub(super) struct DefinitionMoves<'a> {
    stored_definitions: StoredDefinitions,
    owned_functions: OwnedFunctions<'a>,
    results: ClosureResults<'a>,
    undivided: UndividedValues<'a>,
}

impl<'a> DefinitionMoves<'a> {
    pub(super) fn new(results: ClosureResults<'a>, undivided: UndividedValues<'a>) -> Self {
        let program = results.program();
        Self {
            stored_definitions: StoredDefinitions::of(program),
            owned_functions: OwnedFunctions::except(&program.ownership.stored_function_parameters),
            results,
            undivided,
        }
    }

    pub(super) fn of_each(
        &self,
        program: &'a TypedProgram,
    ) -> (Vec<Vec<MoveProblem>>, InferredCopies) {
        let mut inferred_copies = InferredCopies::default();
        let problems = (program
            .modules
            .iter()
            .flat_map(|module| &module.definitions))
        .map(|definition| self.check(definition))
        .map(|report| {
            inferred_copies.extend(report.inferred_copies);
            report.problems
        })
        .collect();
        (problems, inferred_copies)
    }

    fn check(&self, definition: &TypedDefinition) -> MoveReport {
        let owned = OwnedBindings::new(self.results);
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => self
                .checker(owned.owning(self.owned_functions.passed_to(lambda)))
                .check(definition.binding, lambda),
            _ if self.stored_definitions.contains(definition.binding) => {
                self.checker(owned).check_value(&definition.value)
            }
            _ => MoveReport::default(),
        }
    }

    fn checker<'c>(&'c self, owned: OwnedBindings<'c>) -> MoveChecker<'c> {
        MoveChecker::new(&self.stored_definitions, owned, &self.undivided)
    }
}
