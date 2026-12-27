use super::expression_operators::{IndexOperator, UnaryOperator};
use super::promoted_calls::PromotedCalls;
use super::template_expression::TemplateExpression;
use super::template_operation::TemplateOperation;

pub struct EffectFreeOperator<'e, 't> {
    expression: &'e TemplateExpression<'t>,
}

impl<'e, 't> EffectFreeOperator<'e, 't> {
    pub fn of(operation: &'e TemplateOperation<'t>) -> Option<Self> {
        let expression = operation.expression().ok()?;
        (Self::is_operator(expression) && !expression.any(&Self::may_act))
            .then_some(Self { expression })
    }

    pub fn keeps_its_arguments(&self) -> bool {
        !self.expression.any(&Self::may_move)
    }

    pub fn may_panic(&self) -> bool {
        self.expression.any(&|part| match part {
            TemplateExpression::Index(..) | TemplateExpression::Unary(UnaryOperator::Negate, _) => {
                true
            }
            TemplateExpression::Binary(operator, ..) => operator.may_overflow(),
            _ => false,
        })
    }

    pub fn uses_a_rust_trait(&self, matches: impl Fn(&str) -> bool) -> bool {
        self.expression
            .any(&|part| Self::rust_trait(part).is_some_and(&matches))
    }

    fn is_operator(expression: &TemplateExpression) -> bool {
        matches!(
            expression.unwrapped(),
            TemplateExpression::Unary(..) | TemplateExpression::Binary(..)
        )
    }

    fn may_act(expression: &TemplateExpression) -> bool {
        PromotedCalls::is_a_call(expression)
            || matches!(expression, TemplateExpression::Assignment(..))
    }

    fn may_move(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Binary(operator, ..) => operator.makes_a_range(),
            other => !matches!(
                other,
                TemplateExpression::Placeholder(_)
                    | TemplateExpression::Literal(_)
                    | TemplateExpression::Path(_)
                    | TemplateExpression::Group(_)
                    | TemplateExpression::Reference { .. }
                    | TemplateExpression::Cast(..)
                    | TemplateExpression::Field(_)
                    | TemplateExpression::Unary(UnaryOperator::Negate | UnaryOperator::Not, _)
            ),
        }
    }

    fn rust_trait(expression: &TemplateExpression) -> Option<&'static str> {
        match expression {
            TemplateExpression::Unary(operator, _) => Some(operator.rust_trait()),
            TemplateExpression::Binary(operator, ..) => operator.rust_trait(),
            TemplateExpression::Index(..) => Some(IndexOperator::RUST_TRAIT),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EffectFreeOperator;
    use crate::core::ParsedTemplate;

    struct OperatorFixture;

    impl OperatorFixture {
        fn is_effect_free(text: &str) -> bool {
            Self::holds(text, |_| true)
        }

        fn keeps_its_arguments(text: &str) -> bool {
            assert!(Self::is_effect_free(text), "{text}");
            Self::holds(text, |operator| operator.keeps_its_arguments())
        }

        fn may_panic(text: &str) -> bool {
            assert!(Self::is_effect_free(text), "{text}");
            Self::holds(text, |operator| operator.may_panic())
        }

        fn uses(text: &str, rust_trait: &str) -> bool {
            assert!(Self::is_effect_free(text), "{text}");
            Self::holds(text, |operator| {
                operator.uses_a_rust_trait(|used| used == rust_trait)
            })
        }

        fn holds(text: &str, condition: impl Fn(&EffectFreeOperator) -> bool) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            EffectFreeOperator::of(&template.operation()).is_some_and(|found| condition(&found))
        }
    }

    #[test]
    fn finds_an_operator_without_a_call() {
        for text in [
            "{0} + {1}",
            "-{0}",
            "!{0}",
            "{&0} == {&1}",
            "({0} + 1)",
            "{0} && {1}",
        ] {
            assert!(OperatorFixture::is_effect_free(text), "{text}");
        }
    }

    #[test]
    fn finds_that_an_operator_keeps_its_arguments() {
        for text in [
            "{0} + 1",
            "-{0}",
            "!({0} == {1})",
            "&{0} == &{1}",
            "({0} as i64) < i64::MAX",
            "{0}.0 == {1}.0",
        ] {
            assert!(OperatorFixture::keeps_its_arguments(text), "{text}");
        }
    }

    #[test]
    fn finds_that_an_operator_can_panic() {
        for text in [
            "{0} + {1}",
            "{0} - 1",
            "{0} * {1}",
            "{0} / {1}",
            "{0} % 2 == 0",
            "{0} << {1}",
            "{0} >> {1}",
            "-{0}",
            "{0}[{1}] == 1",
        ] {
            assert!(OperatorFixture::may_panic(text), "{text}");
        }
    }

    #[test]
    fn finds_that_an_operator_cannot_panic() {
        for text in ["{0} == {1}", "{0} < 1", "!{0}", "{0} && {1}", "{0} & {1}"] {
            assert!(!OperatorFixture::may_panic(text), "{text}");
        }
    }

    #[test]
    fn finds_that_an_operator_can_move_an_argument() {
        for text in [
            "*{0}",
            "({0}, 1).1 == 1",
            "[{0}][0] == {1}",
            "Some({0}) == None",
            "({0}..{1}) == ({2}..{3})",
            "!(if true {{ {0} }} else {{ {1} }} == {2})",
        ] {
            assert!(!OperatorFixture::keeps_its_arguments(text), "{text}");
        }
    }

    #[test]
    fn finds_none_in_a_call_an_assignment_or_a_plain_value() {
        for text in [
            "{0}.push({1})",
            "{0} + {1}.pop()",
            "-f({0})",
            "!dbg!({0})",
            "{0} = {1}",
            "{0} += 1",
            "() == ({0} = 7)",
            "{0}",
            "()",
            "return {0} + 1",
        ] {
            assert!(!OperatorFixture::is_effect_free(text), "{text}");
        }
    }

    #[test]
    fn names_the_rust_trait_of_each_operator_in_the_template() {
        for (text, rust_trait) in [
            ("-{0}", "std::ops::Neg"),
            ("{0} < {1}", "std::cmp::PartialOrd"),
            ("!({0} + 1 == {1})", "std::ops::Not"),
            ("!({0} + 1 == {1})", "std::ops::Add"),
            ("!({0} + 1 == {1})", "std::cmp::PartialEq"),
            ("{0}[{1}] && true", "std::ops::Index"),
        ] {
            assert!(OperatorFixture::uses(text, rust_trait), "{text}");
        }
    }

    #[test]
    fn names_no_rust_trait_that_the_template_does_not_use() {
        for (text, rust_trait) in [
            ("{0} < {1}", "std::cmp::PartialEq"),
            ("{0} && {1}", "std::ops::BitAnd"),
            ("{0}..{1}", "std::cmp::PartialOrd"),
        ] {
            assert!(!OperatorFixture::uses(text, rust_trait), "{text}");
        }
    }
}
