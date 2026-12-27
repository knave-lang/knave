use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::{CallForm, ConflictingArguments};
use crate::types::PassedCall;

pub struct HoistedArguments<'e> {
    conflicts: ConflictingArguments<'e>,
    last: Option<usize>,
}

impl<'e> HoistedArguments<'e> {
    pub fn of(rules: &OwnerRules<'_>, call: PassedCall<'e>) -> Self {
        let conflicts = ConflictingArguments::of(call);
        let last = (rules.locals().definition_locals())
            .last_conflict(&conflicts)
            .filter(|_| Self::is_a_block(rules, call));
        Self { conflicts, last }
    }

    pub fn up_to(call: PassedCall<'e>, last: usize) -> Self {
        Self {
            conflicts: ConflictingArguments::of(call),
            last: Some(last),
        }
    }

    pub fn are_empty(&self) -> bool {
        self.last.is_none()
    }

    pub fn contain(&self, position: usize) -> bool {
        self.last.is_some_and(|last| position <= last) && !self.conflicts.takes_mutably(position)
    }

    fn is_a_block(rules: &OwnerRules<'_>, call: PassedCall<'_>) -> bool {
        let templates = CalledTemplates::new(rules.program(), rules.plan());
        let locals = rules.locals().definition_locals();
        let form = locals.call_form(call, |callee| templates.of(callee));
        matches!(form, CallForm::BlockOfArguments { .. })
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
            let rules = OwnerRules::new(program.program(), &plan, definition);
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
