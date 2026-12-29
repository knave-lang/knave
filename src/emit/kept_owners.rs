use super::called_templates::CalledTemplates;
use super::emitted_value::EmittedValue;
use super::plan::EmitPlan;
use crate::core::{ParsedTemplate, ResultReads, RustTemplate};
use crate::ownership::ResultTies;
use crate::types::owners::TiedLoans;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub struct KeptOwners<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    is_deferred: bool,
}

impl<'p> KeptOwners<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        value: &impl EmittedValue,
    ) -> Self {
        Self {
            program,
            plan,
            is_deferred: value.is_deferred(),
        }
    }

    pub fn keep_loan_of(&self, lender: &TypedExpr, position: usize) -> bool {
        !self.is_deferred
            || PassedCall::of(lender).is_none_or(|call| self.may_return_a_loan(&call, position))
    }

    fn may_return_a_loan(&self, call: &PassedCall<'_>, position: usize) -> bool {
        match CalledTemplates::new(self.program, self.plan).of(call.callee) {
            Some(template) => {
                TiedLoans::positions(self.program, call).contains(&position)
                    && Self::reads_in_its_result(&template, position)
            }
            None => ResultTies::new(self.program).may_tie(call.callee, position),
        }
    }

    fn reads_in_its_result(template: &RustTemplate, position: usize) -> bool {
        ParsedTemplate::parse(&template.template)
            .is_ok_and(|text| ResultReads::of(&text).include(position))
    }
}

#[cfg(test)]
mod tests {
    use crate::emit::deferred_argument::DeferredArgument;
    use crate::emit::lent_temporaries::LentTemporaries;
    use crate::emit::test_program::TestProgram;

    struct DeferredFixture;

    impl DeferredFixture {
        const DEFINITIONS: &str = "
            (def longer
              (rust \"if {1}.len() > {0}.len() {{ {1} }} else {{ {0} }}\"
                (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
            (def verdict
              (rust \"if {0}.len() > 0 {{ \\\"yes\\\" }} else if {0}.is_empty() {{ \\\"no\\\" }} else {{ \\\"x\\\" }}\"
                (where ('a) (fn ((ref 'a str)) (ref 'a str)))))
            (def pick-or
              (rust \"if {0}.len() > 0 {{ {1} }} else if {0}.is_empty() {{ \\\"no\\\" }} else {{ \\\"x\\\" }}\"
                (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
            (def after-length
              (rust \"&{0}[{1}.len() - {1}.len()..]\"
                (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str)))))
            (type named (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str))))
            (defn named (text other) (println other) text)
            (type second (fn ((ref str) (ref str)) (ref str)))
            (defn second (text other) (println text) other)
            (type whole (fn ((ref str)) (ref str)))
            (defn whole (text) text)
            (type same (where (t) (fn (t) t)))
            (defn same (value) value)
            (def length-in-a-loop
              (rust \"{{ let mut t = 0; for _ in 0..3 {{ t += {0}.len(); }} t }}\"
                (fn ((ref str)) usize)))";

        fn assert_owners(expected: bool, calls: &[&str]) {
            for call in calls {
                assert_eq!(Self::lifts_an_owner(call), expected, "{call}");
            }
        }

        fn lifts_an_owner(call: &str) -> bool {
            let source = format!(
                "{} (defn main () (local n (length-in-a-loop {call})) (println n))",
                Self::DEFINITIONS
            );
            let program = TestProgram::checked(source.leak());
            let plan = program.plan();
            let mut names = |base: &str| base.to_string();
            let [argument] = TestProgram::arguments(program.last_let_value("main")) else {
                panic!("the call has one argument");
            };
            let deferred = DeferredArgument::new(argument);
            let lifted = LentTemporaries::new(program.program(), &plan, &mut names).lift(&deferred);
            !lifted.lifts_nothing()
        }
    }

    #[test]
    fn an_argument_that_the_result_reads_gets_an_owner() {
        DeferredFixture::assert_owners(
            true,
            &[
                "(longer (as-str (str \"a\")) \"b\")",
                "(pick-or \"a\" (as-str (str \"b\")))",
                "(verdict (longer (as-str (str \"a\")) \"b\"))",
                "(longer (named (as-str (str \"a\")) \"b\") \"c\")",
                "(longer (whole (as-str (str \"a\"))) \"b\")",
                "(longer (second \"a\" (as-str (str \"b\"))) \"c\")",
                "(longer (same (as-str (str \"a\"))) \"b\")",
            ],
        );
    }

    #[test]
    fn an_argument_that_the_result_does_not_read_gets_no_owner() {
        DeferredFixture::assert_owners(
            false,
            &[
                "(verdict (as-str (str \"a\")))",
                "(pick-or (as-str (str \"a\")) \"b\")",
                "(after-length \"a\" (as-str (str \"b\")))",
                "(longer (verdict (as-str (str \"a\"))) \"b\")",
                "(longer (named \"a\" (as-str (str \"b\"))) \"c\")",
                "(longer (second (as-str (str \"a\")) \"b\") \"c\")",
            ],
        );
    }
}
