use super::preceded_function::PrecededFunction;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub(super) struct GivenFunction<'a> {
    program: &'a TypedProgram,
}

impl<'a> GivenFunction<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn free_of_its_statements<'e>(
        &self,
        value: &'e TypedExpr,
    ) -> Option<PrecededFunction<'e>> {
        (self.after_statements(value)).filter(|preceded| !preceded.uses_a_local_of_its_statements())
    }

    pub(super) fn uses_a_local_of_its_statements(&self, value: &TypedExpr) -> bool {
        (self.after_statements(value))
            .is_some_and(|preceded| preceded.uses_a_local_of_its_statements())
    }

    pub(super) fn after_statements<'e>(
        &self,
        value: &'e TypedExpr,
    ) -> Option<PrecededFunction<'e>> {
        let preceded = PrecededFunction::at_the_tail(value, self.program);
        (preceded.follows_statements() && self.takes_its_type_from_the_call(preceded.function()))
            .then_some(preceded)
    }

    pub(super) fn takes_its_type_from_the_call(&self, value: &TypedExpr) -> bool {
        self.program.is_function_returning_borrow(&value.ty)
            && match &value.kind {
                TypedExprKind::Fn(lambda) => Self::uses_a_parameter(lambda),
                _ => self.program.template_borrows.is_template(value),
            }
    }

    fn uses_a_parameter(lambda: &TypedLambda) -> bool {
        (lambda.params.iter())
            .any(|param| (lambda.body.expressions()).any(|expr| expr.mentions_local(param.binding)))
    }
}

#[cfg(test)]
mod tests {
    use super::GivenFunction;
    use crate::emit::test_program::TestProgram;

    struct GivenFixture {
        program: TestProgram,
    }

    impl GivenFixture {
        const SOURCE: &str = "
            (type uses-no-local (fn ((ref str)) int))
            (defn uses-no-local (text)
              (local shorten
                (do
                  (local prefix text)
                  (println prefix)
                  (fn ((x (ref str))) (trim x))))
              (len (shorten text)))
            (type uses-a-local (fn ((ref str)) int))
            (defn uses-a-local (text)
              (local shorten
                (do
                  (local prefix text)
                  (fn ((x (ref str))) (println (len prefix)) (trim x))))
              (len (shorten text)))
            (type is-alone (fn ((ref str)) int))
            (defn is-alone (text)
              (local shorten (fn ((x (ref str))) (trim x)))
              (len (shorten text)))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn leaves_its_statements(&self, definition: &str) -> bool {
            GivenFunction::new(self.program.program())
                .free_of_its_statements(self.program.last_let_value(definition))
                .is_some()
        }
    }

    #[test]
    fn a_function_that_uses_no_local_leaves_its_statements() {
        assert!(GivenFixture::new().leaves_its_statements("uses-no-local"));
    }

    #[test]
    fn a_function_that_uses_a_local_stays_with_its_statements() {
        assert!(!GivenFixture::new().leaves_its_statements("uses-a-local"));
    }

    #[test]
    fn a_function_alone_follows_no_statements() {
        assert!(!GivenFixture::new().leaves_its_statements("is-alone"));
    }
}
