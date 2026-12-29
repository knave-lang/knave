use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::emitted_value::EmittedValue;
use super::plan::EmitPlan;
use crate::core::{LiteralResult, ParsedTemplate};
use crate::types::owners::TiedLoans;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub struct KeptOwners<'p> {
    program: &'p TypedProgram,
    definitions: CalleeDefinitions<'p>,
    is_deferred: bool,
    is_repeated: bool,
}

impl<'p> KeptOwners<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        value: &impl EmittedValue,
    ) -> Self {
        Self {
            program,
            definitions: CalleeDefinitions::new(plan),
            is_deferred: value.is_deferred(),
            is_repeated: value.is_repeated(),
        }
    }

    pub fn keeps_owners_of(&self, template_call: &TypedExpr) -> bool {
        !self.is_deferred
            || PassedCall::of(template_call).is_some_and(|call| {
                !TiedLoans::positions(self.program, &call).is_empty()
                    && !self.drops_between_uses(call.callee)
            })
    }

    fn drops_between_uses(&self, callee: &TypedExpr) -> bool {
        self.is_repeated && self.returns_only_literals(callee)
    }

    fn returns_only_literals(&self, callee: &TypedExpr) -> bool {
        let CalleeDefinition::Template { template, .. } = self.definitions.of(callee) else {
            return false;
        };
        template
            .texts()
            .all(|text| ParsedTemplate::parse(text).is_ok_and(|text| LiteralResult::is_of(&text)))
    }
}

#[cfg(test)]
mod tests {
    use crate::emit::deferred_argument::DeferredArgument;
    use crate::emit::lent_temporaries::LentTemporaries;
    use crate::emit::test_program::TestProgram;

    struct RepeatedFixture;

    impl RepeatedFixture {
        fn lifts_an_owner(call: &str, uses: usize) -> bool {
            let source = format!(
                "(def longer
                  (rust \"if {{1}}.len() > {{0}}.len() {{{{ {{1}} }}}} else {{{{ {{0}} }}}}\"
                    (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
                (def verdict
                  (rust \"if {{0}}.len() > 0 {{{{ \\\"yes\\\" }}}} else if {{0}}.is_empty() {{{{ \\\"no\\\" }}}} else {{{{ \\\"x\\\" }}}}\"
                    (where ('a) (fn ((ref 'a str)) (ref 'a str)))))
                (def length-in-a-loop
                  (rust \"{{{{ let mut t = 0; for _ in 0..3 {{{{ t += {{0}}.len(); }}}} t }}}}\"
                    (fn ((ref str)) usize)))
                (defn main ()
                  (local n (length-in-a-loop {call}))
                  (println n))"
            );
            let program = TestProgram::checked(source.leak());
            let plan = program.plan();
            let mut names = |base: &str| base.to_string();
            let [argument] = TestProgram::arguments(program.last_let_value("main")) else {
                panic!("the call has one argument");
            };
            let deferred = DeferredArgument::new(argument, uses);
            let lifted = LentTemporaries::new(program.program(), &plan, &mut names).lift(&deferred);
            !lifted.lifts_nothing()
        }
    }

    #[test]
    fn a_repeated_argument_keeps_an_owner_only_if_its_text_can_return_what_it_borrows() {
        let verdict = "(verdict (as-str (str \"a\")))";
        let longer = "(longer (as-str (str \"a\")) \"b\")";
        assert!(RepeatedFixture::lifts_an_owner(verdict, 1));
        assert!(!RepeatedFixture::lifts_an_owner(verdict, 2));
        assert!(RepeatedFixture::lifts_an_owner(longer, 1));
        assert!(RepeatedFixture::lifts_an_owner(longer, 2));
    }
}
