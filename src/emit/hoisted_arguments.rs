use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::conflicting_arguments::ConflictingArguments;
use super::owner_rules::OwnerRules;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct HoistedArguments<'e> {
    conflicts: ConflictingArguments<'e>,
    last: Option<usize>,
}

impl<'e> HoistedArguments<'e> {
    pub fn of(rules: &OwnerRules<'_>, call: PassedCall<'e>) -> Self {
        let conflicts = ConflictingArguments::of(call.callee, call.arguments);
        let last = Self::passes_its_arguments_in_order(rules, call.callee)
            .then(|| {
                conflicts
                    .last()
                    .max(Self::last_mentioning_mutable(rules, call))
            })
            .flatten();
        Self { conflicts, last }
    }

    pub fn are_empty(&self) -> bool {
        self.last.is_none()
    }

    pub fn contain(&self, position: usize) -> bool {
        self.last.is_some_and(|last| position <= last) && !self.conflicts.takes_mutably(position)
    }

    fn passes_its_arguments_in_order(rules: &OwnerRules<'_>, callee: &TypedExpr) -> bool {
        let traits = rules.program().declarations.traits();
        let is_trait_method = matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding))
            if traits.methods().get(binding).is_some());
        let definition = CalleeDefinitions::new(rules.plan()).of(callee);
        !is_trait_method
            && !matches!(definition, CalleeDefinition::Template { .. })
            && TypedLambda::inlinable_literal(callee).is_none()
    }

    fn last_mentioning_mutable(
        rules: &OwnerRules<'_>,
        PassedCall { callee, arguments }: PassedCall<'_>,
    ) -> Option<usize> {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = callee.kind else {
            return None;
        };
        (rules.locals().is_mutable(local))
            .then(|| (arguments.iter()).rposition(|argument| argument.value.mentions_local(local)))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::HoistedArguments;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::PassedCall;

    struct HoistFixture;

    impl HoistFixture {
        const SOURCE: &'static str = "
            (defn note! (log g text) (push! log text) (println g) text)
            (deftrait noted (noted! (fn ((mut self) int int) int)))
            (impl noted (vec int) (noted! (v a b) (push! v a) b))
            (defn nested ()
              (local logs (vec))
              (local x (note! logs 1 (note! logs 2 \"s\")))
              (len x))
            (defn single ()
              (local logs (vec))
              (local x (note! logs 1 \"s\"))
              (len x))
            (defn of-a-trait ()
              (local logs (vec 1))
              (local x (noted! logs 1 (noted! logs 2 3)))
              x)
            (defn main ()
              (println (nested) (single) (of-a-trait)))";

        fn hoisted(function: &str) -> Vec<usize> {
            let program = TestProgram::with_inferred_modes(Self::SOURCE);
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, program.definition(function));
            let call = PassedCall::of(program.last_let_value(function)).expect("a call");
            let hoisted = HoistedArguments::of(&rules, call);
            let positions: Vec<_> = (0..call.arguments.len())
                .filter(|position| hoisted.contain(*position))
                .collect();
            assert_eq!(positions.is_empty(), hoisted.are_empty());
            positions
        }
    }

    #[test]
    fn the_arguments_up_to_the_last_conflict_are_hoisted() {
        assert_eq!(HoistFixture::hoisted("nested"), [1, 2]);
    }

    #[test]
    fn a_call_with_no_conflict_hoists_nothing() {
        assert!(HoistFixture::hoisted("single").is_empty());
    }

    #[test]
    fn a_trait_method_hoists_nothing() {
        assert!(HoistFixture::hoisted("of-a-trait").is_empty());
    }
}
