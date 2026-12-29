use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use crate::types::{TypedArgument, TypedExpr};

#[derive(Clone)]
pub struct DeferredArgument<'e> {
    argument: Cow<'e, TypedArgument>,
    uses: usize,
}

impl<'e> DeferredArgument<'e> {
    pub fn new(argument: &'e TypedArgument, uses: usize) -> Self {
        Self {
            argument: Cow::Borrowed(argument),
            uses,
        }
    }

    pub fn into_argument(self) -> Cow<'e, TypedArgument> {
        self.argument
    }
}

impl EmittedValue for DeferredArgument<'_> {
    fn expression(&self) -> &TypedExpr {
        &self.argument.value
    }

    fn with_expression(&self, expression: TypedExpr) -> Self {
        Self {
            argument: Cow::Owned(self.argument.with_expression(expression)),
            uses: self.uses,
        }
    }

    fn outlives_its_statement(&self) -> bool {
        false
    }

    fn is_deferred(&self) -> bool {
        true
    }

    fn is_repeated(&self) -> bool {
        self.uses > 1
    }
}

#[cfg(test)]
mod tests {
    use super::DeferredArgument;
    use crate::emit::lent_temporaries::LentTemporaries;
    use crate::emit::test_program::TestProgram;

    #[test]
    fn leaves_a_matched_name_in_a_deferred_argument_to_its_arm() {
        let program = TestProgram::checked(
            "(def length-thrice
              (rust \"{{ let mut total = 0; for _ in 0..3 {{ total += {0}.len(); }} total }}\"
                (fn ((ref str)) usize)))
            (defn main ()
              (local n (length-thrice (match (str \"a\") (y (as-str y)))))
              (println n))",
        );
        let plan = program.plan();
        let mut names = |base: &str| base.to_string();
        let [argument] = TestProgram::arguments(program.last_let_value("main")) else {
            panic!("the call has one argument");
        };
        let deferred = DeferredArgument::new(argument, 1);
        let lifted = LentTemporaries::new(program.program(), &plan, &mut names).lift(&deferred);
        assert!(lifted.lifts_nothing());
    }
}
