use super::template_text::TemplateText;
use crate::core::{ParsedTemplate, RustTemplate};
use crate::ownership::regions::{UserRust, UserRustTypes};
use crate::types::owners::LendingExpression;
use crate::types::{Borrow, BorrowingTypes, PassedCall, Type, TypedProgram};

pub(super) struct ResultBorrows<'a> {
    program: &'a TypedProgram,
    template: &'a RustTemplate,
    call: PassedCall<'a>,
    borrowing_types: BorrowingTypes<'a>,
}

impl<'a> ResultBorrows<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        template: &'a RustTemplate,
        call: PassedCall<'a>,
    ) -> Self {
        Self {
            program,
            template,
            call,
            borrowing_types: BorrowingTypes::of(program),
        }
    }

    pub(super) fn may_reach(&self, positions: &[usize]) -> bool {
        self.are_tied_to(positions)
            || (self.may_be_hidden() && self.may_reach_an_owned_value(positions))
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
            || self.borrowing_types.keeps_borrow(result)
            || UserRustTypes::of(UserRust::of(self.program)).occur_in(result)
    }

    fn may_reach_an_owned_value(&self, positions: &[usize]) -> bool {
        let parsed = ParsedTemplate::parse(&self.template.template)
            .expect("the expansion stage checked the template");
        let text = TemplateText::new(parsed.pieces());
        (positions.iter()).any(|position| self.lends_an_owned_value(&text, *position))
    }

    fn lends_an_owned_value(&self, text: &TemplateText, position: usize) -> bool {
        let argument = &self.call.arguments[position];
        let value = &argument.value;
        if self.borrowing_types.keeps_borrow(&value.ty) {
            return LendingExpression::new(value).may_lend();
        }
        let is_lent = argument.borrow == Borrow::Shared || text.borrows_argument(position);
        is_lent && !value.is_place()
    }
}

#[cfg(test)]
mod tests {
    use super::ResultBorrows;
    use crate::core::{RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::PassedCall;

    struct ResultFixture<'s> {
        parameter: &'s str,
        result: &'s str,
        text: &'s str,
    }

    impl ResultFixture<'_> {
        const LENT: Self = Self {
            parameter: "(ref (vec int))",
            result: "(iterator int)",
            text: "{1}.iter().copied()",
        };

        fn may_reach(&self, argument: &str) -> bool {
            let Self {
                parameter, result, ..
            } = self;
            let source = LambdaSource::new(&format!(
                "(deftype pairs (rust \"std::slice::Iter<'_, i64>\"))\n(type same (fn ((ref (vec int))) (ref (vec int))))\n(defn same (v) v)\n(def made (rust \"unused\" (where ('a) (fn ((mut (vec int)) {parameter}) {result}))))\n(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local found (made w {argument})))"
            ));
            let found = source.bound("found");
            let call = PassedCall::of(found).expect("the value is a call");
            let hole = TypeExpr::new(TypeExprKind::Hole, found.span);
            let template = RustTemplate::without_clauses(self.text, hole, TextOrigin::Written);
            ResultBorrows::of(source.program(), &template, call).may_reach(&[1])
        }
    }

    #[test]
    fn a_result_that_can_hide_a_borrow_may_reach_an_owned_value() {
        for result in [
            "(iterator int)",
            "(option (iterator int))",
            "(vec (iterator int))",
            "pairs",
            "(option pairs)",
            "(fn (int) int)",
        ] {
            let fixture = ResultFixture {
                result,
                ..ResultFixture::LENT
            };
            assert!(fixture.may_reach("(vec 1)"), "{result}");
            assert!(fixture.may_reach("(clone v)"), "{result}");
        }
    }

    #[test]
    fn a_plain_result_reaches_no_owned_value() {
        let fixture = ResultFixture {
            result: "(vec int)",
            ..ResultFixture::LENT
        };
        assert!(!fixture.may_reach("(vec 1)"));
    }

    #[test]
    fn a_hidden_borrow_of_a_place_outlives_the_block() {
        for argument in ["v", "(same v)"] {
            assert!(!ResultFixture::LENT.may_reach(argument), "{argument}");
        }
    }

    #[test]
    fn a_written_lifetime_reaches_a_place() {
        let fixture = ResultFixture {
            parameter: "(ref 'a (vec int))",
            result: "(ref 'a (vec int))",
            text: "{1}",
        };
        assert!(fixture.may_reach("v"));
    }

    #[test]
    fn a_reference_parameter_lends_a_value_that_the_text_passes_on() {
        let fixture = ResultFixture {
            text: "<[_]>::iter({1}).copied()",
            ..ResultFixture::LENT
        };
        assert!(fixture.may_reach("(vec 1)"));
    }

    #[test]
    fn a_reference_to_a_temporary_is_reached() {
        assert!(ResultFixture::LENT.may_reach("(same (vec 1))"));
    }

    #[test]
    fn a_text_may_borrow_a_value_that_its_parameter_takes() {
        for (text, reached) in [
            ("{1}.iter().copied()", true),
            ("(&{1}).iter().copied()", true),
            ("(&mut {1}).drain(..)", true),
            ("<[_]>::iter({&1}).copied()", true),
            ("Vec::into_iter({1})", false),
            ("((&{0}).len(), Vec::into_iter({1})).1", false),
        ] {
            let fixture = ResultFixture {
                parameter: "(vec int)",
                text,
                ..ResultFixture::LENT
            };
            assert_eq!(fixture.may_reach("(vec 1)"), reached, "{text}");
            assert!(!fixture.may_reach("v"), "{text}");
        }
    }
}
