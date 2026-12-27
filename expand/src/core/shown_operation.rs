use super::expression_operators::UnaryOperator;
use super::primitive::PrimitiveType;
use super::promoted_calls::PromotedCalls;
use super::template_expression::TemplateExpression;
use super::template_operation::TemplateOperation;

pub struct ShownOperation<'o, 't> {
    operation: &'o TemplateOperation<'t>,
}

impl<'o, 't> ShownOperation<'o, 't> {
    const SILENT_NAMES: [&'static str; 3] = ["true", "false", "None"];

    pub fn new(operation: &'o TemplateOperation<'t>) -> Self {
        Self { operation }
    }

    pub fn shows_nothing(&self) -> bool {
        (self.operation.expression()).is_ok_and(Self::is_silent)
    }

    pub fn only_assigns(&self) -> bool {
        self.operation.expression().is_ok_and(|expression| {
            matches!(
                expression.unwrapped(),
                TemplateExpression::Assignment(None, place, value)
                    if Self::is_silent(place) && Self::is_silent(value)
            )
        })
    }

    fn is_silent(expression: &TemplateExpression) -> bool {
        Self::is_silent_itself(expression) && Self::has_silent_parts(expression)
    }

    fn is_silent_itself(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Placeholder(_)
            | TemplateExpression::Literal(_)
            | TemplateExpression::Reference { .. }
            | TemplateExpression::Cast(..)
            | TemplateExpression::Field(_)
            | TemplateExpression::Group(_)
            | TemplateExpression::Tuple(_)
            | TemplateExpression::Array(_)
            | TemplateExpression::Block(_)
            | TemplateExpression::If(..) => true,
            TemplateExpression::Path(segments) => Self::is_a_silent_constant(segments),
            TemplateExpression::Binary(operator, ..) => operator.never_stops(),
            TemplateExpression::Unary(operator, _) => *operator != UnaryOperator::Negate,
            TemplateExpression::Call(..) | TemplateExpression::Macro(..) => {
                PromotedCalls::value(expression).is_some()
            }
            TemplateExpression::MethodCall(..)
            | TemplateExpression::Index(..)
            | TemplateExpression::Closure(_)
            | TemplateExpression::Assignment(..)
            | TemplateExpression::Let(_)
            | TemplateExpression::Match(..) => false,
        }
    }

    fn has_silent_parts(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Call(_, arguments) => arguments.iter().all(Self::is_silent),
            _ => expression.children().into_iter().all(Self::is_silent),
        }
    }

    fn is_a_silent_constant(segments: &[&str]) -> bool {
        match segments {
            [name] => Self::SILENT_NAMES.contains(name),
            [owner, _] => PrimitiveType::named_in_rust(owner).is_some(),
            _ => false,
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
            "({0}, 1).0",
            "if {0} {{ 1 }} else {{ 2 }}",
            "true",
            "None",
            "i64::MAX",
            "i64::max_value()",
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
            "COUNTS",
            "*COUNTS",
            "crate::COUNTS",
            "crate::counts::TOTAL",
            "(|| {0})()",
            "|| {0}",
            "Some({0} + 1)",
            "({0} + 1, 1).0",
            "match {0} {{ _ => 1 }}",
            "{{ let a = {0}; a }}",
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
