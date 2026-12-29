use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct LiteralResult;

impl LiteralResult {
    pub fn is_of(template: &ParsedTemplate) -> bool {
        template
            .operation()
            .expression()
            .is_ok_and(Self::is_only_literals)
    }

    fn is_only_literals(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Literal(_) => true,
            TemplateExpression::Group(value) => Self::is_only_literals(value),
            TemplateExpression::Block(items) => items.last().is_some_and(Self::is_only_literals),
            TemplateExpression::If(_, then, Some(otherwise)) => {
                Self::is_only_literals(then) && Self::is_only_literals(otherwise)
            }
            TemplateExpression::Match(_, arms) => arms.iter().all(Self::is_only_literals),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LiteralResult;
    use crate::core::ParsedTemplate;

    #[test]
    fn only_a_text_whose_every_value_is_a_literal_has_a_literal_result() {
        for (text, is_literal) in [
            ("\"a\"", true),
            ("(\"a\")", true),
            ("{{ let n = {0}; \"a\" }}", true),
            ("if {0}.len() > 0 {{ \"a\" }} else {{ \"b\" }}", true),
            (
                "if {0} {{ \"a\" }} else if {1} {{ \"b\" }} else {{ \"c\" }}",
                true,
            ),
            ("match {0} {{ 0 => \"a\", _ => \"b\" }}", true),
            ("{0}", false),
            ("({0})", false),
            ("{{ {0} }}", false),
            ("if {0} {{ {1} }} else {{ \"b\" }}", false),
            ("if {0} {{ \"a\" }} else {{ {1} }}", false),
            ("match {0} {{ 0 => {1}, _ => \"b\" }}", false),
            ("{0}.trim()", false),
        ] {
            let template = ParsedTemplate::parse(text).expect("a template");
            assert_eq!(LiteralResult::is_of(&template), is_literal, "{text}");
        }
    }
}
