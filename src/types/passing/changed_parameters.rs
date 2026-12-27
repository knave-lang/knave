use std::mem;

use super::change_walk::{ChangeWalk, ChangingFunction};
use super::changed_positions::ChangedPositions;
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedLambda};

#[derive(Default)]
pub(in crate::types) struct ChangedParameters {
    positions: ChangedPositions,
    group_may_change: bool,
}

impl ChangedParameters {
    pub(in crate::types) fn note_mutable_borrow(&mut self) {
        self.group_may_change = true;
    }

    pub(in crate::types) fn note_call(&mut self, callee: &TypedExpr) {
        self.group_may_change = self.group_may_change || self.may_change_an_argument(callee);
    }

    pub(in crate::types) fn record_group<'d>(
        &mut self,
        group: impl Iterator<Item = &'d TypedDefinition>,
    ) {
        if !mem::take(&mut self.group_may_change) {
            return;
        }
        let functions: Vec<_> = group
            .filter_map(|definition| Some((definition.binding, definition.value.lambda_value()?)))
            .filter(|(_, lambda)| Self::infers_a_parameter(lambda))
            .collect();
        while self.extends_for_another_pass(&functions) {}
    }

    pub(in crate::types) fn include(&self, function: BindingId, position: usize) -> bool {
        self.positions.include(function, position)
    }

    fn may_change_an_argument(&self, callee: &TypedExpr) -> bool {
        let parameters = callee.ty.parameters().unwrap_or_default();
        (parameters.iter()).any(|parameter| matches!(parameter, Type::Mut(..)))
            || self.positions.changed_by(callee).is_some()
    }

    fn infers_a_parameter(lambda: &TypedLambda) -> bool {
        lambda.params.iter().any(|parameter| !parameter.annotated)
    }

    fn extends_for_another_pass(&mut self, functions: &[ChangingFunction<'_>]) -> bool {
        let mut grew = false;
        let mut calls_the_group = false;
        for (function, lambda) in functions {
            let mut walk = ChangeWalk::new(&self.positions, functions);
            let changed = walk.positions_changed_in(lambda);
            calls_the_group |= walk.calls_the_group();
            grew |= self.positions.grow(*function, changed);
        }
        grew && calls_the_group
    }
}

#[cfg(test)]
mod tests {
    use crate::types::collected_program_fixture::CollectedProgramFixture;
    use crate::types::component::{DefinitionChecks, NoProbes};
    use crate::types::impls::ImplAbsorption;

    struct ChangesFixture {
        program: CollectedProgramFixture,
    }

    impl ChangesFixture {
        const RECURSIVE_GROUP: &str = "(defn probe! (place value rounds)
               (if (> rounds 0) (put! place value (- rounds 1)) (println rounds)))
             (defn put! (place value rounds)
               (set! place value)
               (probe! place value rounds))";

        fn record(text: &str) -> Self {
            let mut program = CollectedProgramFixture::new(text);
            let (checker, graph) = program.checker_and_graph();
            let mut absorption = ImplAbsorption::new(checker.declarations.traits().impls());
            DefinitionChecks::new(checker, &graph, &mut NoProbes).check(None, &mut absorption);
            Self { program }
        }

        fn changes_at(&mut self, name: &str, position: usize) -> bool {
            let (checker, graph) = self.program.checker_and_graph();
            let function = (graph.definitions().iter())
                .map(|definition| definition.binding)
                .find(|binding| checker.bindings.get(*binding).name() == name)
                .expect("the function is defined");
            let facts = &checker.collected.checking_facts;
            facts.changed_parameters.include(function, position)
        }
    }

    #[test]
    fn only_the_parameter_that_a_set_changes_is_recorded() {
        let mut changes = ChangesFixture::record("(defn probe! (place value) (set! place value))");
        assert!(changes.changes_at("probe!", 0));
        assert!(!changes.changes_at("probe!", 1));
    }

    #[test]
    fn a_change_reaches_each_function_of_a_recursive_group() {
        let mut changes = ChangesFixture::record(ChangesFixture::RECURSIVE_GROUP);
        assert!(changes.changes_at("probe!", 0));
        assert!(!changes.changes_at("probe!", 1));
    }

    #[test]
    fn a_parameter_lent_with_mut_is_changed() {
        let mut changes = ChangesFixture::record(
            "(defn put! (place value) (set! place value))
             (defn probe! (place value) (put! (mut place) value))",
        );
        assert!(changes.changes_at("probe!", 0));
    }

    #[test]
    fn a_parameter_passed_to_a_function_that_changes_it_is_changed() {
        let mut changes = ChangesFixture::record(
            "(defn put! (place value) (set! place value))
             (defn probe! (place value) (put! place value))",
        );
        assert!(changes.changes_at("probe!", 0));
        assert!(!changes.changes_at("probe!", 1));
    }

    #[test]
    fn a_parameter_passed_to_a_written_mut_parameter_is_changed() {
        let mut changes = ChangesFixture::record(
            "(type put! (fn ((mut int) int) unit))
             (defn put! (place value) (set! place value))
             (defn probe! (place) (put! place 5))",
        );
        assert!(changes.changes_at("probe!", 0));
    }

    #[test]
    fn a_parameter_that_a_local_borrows_with_mut_is_changed() {
        let mut changes =
            ChangesFixture::record("(defn probe! (place) (let (lent (mut place)) (println lent)))");
        assert!(changes.changes_at("probe!", 0));
    }

    #[test]
    fn a_change_reaches_a_group_that_calls_only_itself() {
        let mut changes = ChangesFixture::record(
            "(defn probe! (place value) (put! place value))
             (defn put! (place value) (set! place value) (probe! place value))",
        );
        assert!(changes.changes_at("probe!", 0));
    }

    #[test]
    fn a_parameter_that_a_loop_changes_is_changed() {
        let mut changes = ChangesFixture::record(
            "(defn probe! (place value)
               (loop (n 0) (set! place value) (if (> n 3) n (recur (+ n 1)))))",
        );
        assert!(changes.changes_at("probe!", 0));
    }
}
