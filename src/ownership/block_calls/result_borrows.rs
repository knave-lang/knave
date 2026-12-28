use crate::ownership::regions::{UserRust, UserRustTypes};
use crate::types::{BorrowingTypes, PassedCall, Type, TypedProgram};

pub(super) struct ResultBorrows<'a> {
    program: &'a TypedProgram,
    call: PassedCall<'a>,
}

impl<'a> ResultBorrows<'a> {
    pub(super) fn of(program: &'a TypedProgram, call: PassedCall<'a>) -> Self {
        Self { program, call }
    }

    pub(super) fn may_reach(&self, positions: &[usize]) -> bool {
        self.are_tied_to(positions) || self.may_be_hidden()
    }

    fn are_tied_to(&self, positions: &[usize]) -> bool {
        self.program
            .template_borrows
            .read_template(self.call.callee, false, |_, ties| {
                ties.is_some_and(|ties| {
                    (positions.iter()).any(|position| ties.tie_at(*position).is_some())
                })
            })
    }

    fn may_be_hidden(&self) -> bool {
        let Type::Function(_, _, result) = &self.call.callee.ty else {
            return false;
        };
        result.holds_function()
            || BorrowingTypes::of(self.program).keeps_borrow(result)
            || UserRustTypes::of(UserRust::of(self.program)).occur_in(result)
    }
}

#[cfg(test)]
mod tests {
    use super::ResultBorrows;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::PassedCall;

    struct ResultFixture;

    impl ResultFixture {
        fn may_reach(signature: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "(deftype pairs (rust \"std::slice::Iter<'_, i64>\"))\n(def made (rust \"unused\" (where ('a b) {signature})))\n(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local found (made w v)))"
            ));
            let call = PassedCall::of(source.bound("found")).expect("the value is a call");
            ResultBorrows::of(source.program(), call).may_reach(&[1])
        }
    }

    #[test]
    fn a_result_that_can_hide_a_borrow_may_reach_each_argument() {
        for result in [
            "(iterator int)",
            "(option (iterator int))",
            "(vec (iterator int))",
            "pairs",
            "(option pairs)",
            "(fn (int) int)",
            "(option (fn (int) int))",
        ] {
            for parameter in ["(ref (vec int))", "(vec int)"] {
                let signature = format!("(fn ((mut (vec int)) {parameter}) {result})");
                assert!(ResultFixture::may_reach(&signature), "{signature}");
            }
        }
    }

    #[test]
    fn a_plain_result_reaches_no_argument() {
        assert!(!ResultFixture::may_reach(
            "(fn ((mut (vec int)) b) (vec int))"
        ));
    }

    #[test]
    fn a_written_lifetime_reaches_its_argument() {
        assert!(ResultFixture::may_reach(
            "(fn ((mut (vec int)) (ref 'a (vec int))) (ref 'a (vec int)))"
        ));
    }

    #[test]
    fn a_type_variable_of_the_result_reaches_its_argument() {
        assert!(ResultFixture::may_reach("(fn ((mut (vec int)) b) b)"));
    }
}
