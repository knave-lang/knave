use super::expression_operators::UnaryOperator;
use super::promoted_calls::PromotedCalls;
use super::template_expression::TemplateExpression;
use super::template_operation::TemplateOperation;

pub struct ShownOperation<'o, 't> {
    operation: &'o TemplateOperation<'t>,
}

impl<'o, 't> ShownOperation<'o, 't> {
    pub fn new(operation: &'o TemplateOperation<'t>) -> Self {
        Self { operation }
    }

    pub fn shows_nothing(&self) -> bool {
        (self.operation.expression()).is_ok_and(|expression| !Self::may_show(expression))
    }

    pub fn only_assigns(&self) -> bool {
        self.operation.expression().is_ok_and(|expression| {
            matches!(
                expression.unwrapped(),
                TemplateExpression::Assignment(None, place, value)
                    if !Self::may_show(place) && !Self::may_show(value)
            )
        })
    }

    fn may_show(expression: &TemplateExpression) -> bool {
        expression.any(&Self::acts_or_may_stop)
    }

    fn acts_or_may_stop(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Assignment(..) | TemplateExpression::Index(..) => true,
            TemplateExpression::Unary(operator, _) => *operator == UnaryOperator::Negate,
            TemplateExpression::Binary(operator, ..) => operator.may_stop(),
            _ => PromotedCalls::is_a_call(expression),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ShownOperation;
    use crate::core::ParsedTemplate;

    struct ShowingFixture;

    impl ShowingFixture {
        fn shows_nothing(text: &str) -> bool {
            Self::holds(text, |shown| shown.shows_nothing())
        }

        fn only_assigns(text: &str) -> bool {
            Self::holds(text, |shown| shown.only_assigns())
        }

        fn holds(text: &str, condition: impl Fn(&ShownOperation) -> bool) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            condition(&ShownOperation::new(&template.operation()))
        }
    }

    #[test]
    fn an_operator_that_cannot_stop_shows_nothing() {
        for text in [
            "{&0} == {&1}",
            "{0} < {1}",
            "!{0}",
            "{0} && {1}",
            "{0} & 1",
            "{0} as f64",
            "{0}.0",
            "Some({0})",
            "i64::MAX",
        ] {
            assert!(ShowingFixture::shows_nothing(text), "{text}");
        }
    }

    #[test]
    fn a_call_an_assignment_and_a_part_that_can_stop_show_their_place() {
        for text in [
            "crate::rt::read_line()",
            "{0}.len()",
            "println!(\"{{}}\", {0})",
            "{0} = {1}",
            "{0} / {1}",
            "{0} % {1}",
            "{0} * {1}",
            "{0} + 1 == {1}",
            "{0} - 1",
            "{0} << 1",
            "{0} >> 1",
            "-{0}",
            "&{0}[{1}]",
            "{0}?",
        ] {
            assert!(!ShowingFixture::shows_nothing(text), "{text}");
        }
    }

    #[test]
    fn only_a_plain_assignment_only_assigns() {
        assert!(ShowingFixture::only_assigns("{0} = {1}"));
        assert!(ShowingFixture::only_assigns("*{0} = {1}"));
        for text in [
            "{0} += {1}",
            "{0}[{1}] = {2}",
            "{0} = f({1})",
            "{0} == {1}",
            "{0}? = {1}",
        ] {
            assert!(!ShowingFixture::only_assigns(text), "{text}");
        }
    }
}
