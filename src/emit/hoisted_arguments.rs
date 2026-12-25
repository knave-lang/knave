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
        let last = (conflicts.last())
            .max(Self::last_mentioning_mutable(rules, call))
            .filter(|_| Self::passes_its_arguments_in_order(rules, call.callee));
        Self { conflicts, last }
    }

    pub fn are_empty(&self) -> bool {
        self.last.is_none()
    }

    pub fn contain(&self, position: usize) -> bool {
        self.last.is_some_and(|last| position <= last) && !self.conflicts.takes_mutably(position)
    }

    fn passes_its_arguments_in_order(rules: &OwnerRules<'_>, callee: &TypedExpr) -> bool {
        let definition = CalleeDefinitions::new(rules.plan()).of(callee);
        !matches!(definition, CalleeDefinition::Template { .. })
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
    use crate::emit::mutable_locals::MutableLocals;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::PassedCall;

    struct HoistFixture;

    impl HoistFixture {
        const SOURCE: &'static str = "
            (defn note! (log g text) (push! log text) (println g) text)
            (deftrait noted (noted! (fn (self (mut (vec int)) int) int) argument-2))
            (impl noted int (noted! (a log b) (push! log a) b))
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
              (local x (noted! 1 logs (noted! 2 logs 3)))
              x)
            (defn note-both! (log a b) (push! log a) (println b) b)
            (defn followed ()
              (local logs (vec \"s\"))
              (local x (note-both! logs (note! logs 2 \"s\") \"t\"))
              (len x))
            (def add! (rust \"{{ {0}.push({1}); {1} }}\"
              (where ('a) (fn ((mut (vec (ref 'a str))) (ref 'a str)) (ref 'a str)))))
            (defn of-a-template ()
              (local logs (vec \"s\"))
              (local x (add! logs (note! logs 2 \"s\")))
              (len x))
            (defn of-a-closure ()
              (local logs (vec \"s\"))
              (local x ((fn ((log (mut (vec (ref str)))) text) (push! log text) text) logs (note! logs 2 \"s\")))
              (len x))
            (defn of-a-changing-closure ()
              (local total 0)
              (local step (fn (a b) (set! total (+ total a)) (+ total b)))
              (local x (step 1 (step 2 3)))
              x)
            (defn main ()
              (println (nested) (single) (of-a-trait) (followed) (of-a-template) (of-a-closure)
                (of-a-changing-closure)))";

        fn hoisted(function: &str) -> Vec<usize> {
            let program = TestProgram::with_inferred_modes(Self::SOURCE);
            let plan = program.plan();
            let definition = program.definition(function);
            let mutable = MutableLocals::of_definition(program.program(), definition);
            let rules = OwnerRules::new(program.program(), &plan, mutable.into_facts(definition));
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
    fn an_argument_that_calls_the_same_changing_closure_is_hoisted() {
        assert_eq!(HoistFixture::hoisted("of-a-changing-closure"), [0, 1]);
    }

    #[test]
    fn a_call_with_no_conflict_hoists_nothing() {
        assert!(HoistFixture::hoisted("single").is_empty());
    }

    #[test]
    fn an_argument_after_the_last_conflict_stays_in_place() {
        assert_eq!(HoistFixture::hoisted("followed"), [1]);
    }

    #[test]
    fn a_template_hoists_nothing() {
        assert!(HoistFixture::hoisted("of-a-template").is_empty());
    }

    #[test]
    fn a_closure_called_in_place_hoists_nothing() {
        assert!(HoistFixture::hoisted("of-a-closure").is_empty());
    }

    #[test]
    fn a_trait_method_hoists_nothing() {
        assert!(HoistFixture::hoisted("of-a-trait").is_empty());
    }
}
