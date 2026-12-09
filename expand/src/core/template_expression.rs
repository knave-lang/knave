pub use super::expression_tree::{TemplateExpression, TemplateLiteral};
use super::lexeme::Lexeme;
use super::template_parser::TemplateParser;
use super::template_tokens::Unsupported;

impl<'t> TemplateExpression<'t> {
    pub fn parse(lexemes: &[Lexeme<'t>]) -> Result<Self, Unsupported> {
        TemplateParser::parse(lexemes)
    }

    pub fn unwrapped(&self) -> &Self {
        match self {
            Self::Group(inside) => inside.unwrapped(),
            other => other,
        }
    }

    pub fn placeholder(&self) -> Option<usize> {
        match self.unwrapped() {
            Self::Placeholder(index) => Some(*index),
            _ => None,
        }
    }

    pub fn any(&self, matches: &impl Fn(&Self) -> bool) -> bool {
        matches(self) || self.children().into_iter().any(|child| child.any(matches))
    }

    pub fn operator_operands(&self) -> Vec<&Self> {
        match self {
            Self::Unary(_, value) | Self::Reference { value, .. } => vec![value],
            Self::Binary(operator, left, right) if !operator.makes_a_range() => {
                vec![left, right]
            }
            Self::Assignment(_, _, value) => vec![value],
            _ => Vec::new(),
        }
    }

    pub fn children(&self) -> Vec<&Self> {
        match self {
            Self::Placeholder(_) | Self::Literal(_) | Self::Path(_) | Self::Macro(_) => Vec::new(),
            Self::Reference { value, .. }
            | Self::Unary(_, value)
            | Self::Cast(value, _)
            | Self::Field(value)
            | Self::Closure(value)
            | Self::Group(value) => vec![value],
            Self::Binary(_, left, right)
            | Self::Index(left, right)
            | Self::Assignment(_, left, right) => vec![left, right],
            Self::Call(head, rest) | Self::MethodCall(head, rest) => {
                std::iter::once(head.as_ref()).chain(rest).collect()
            }
            Self::Block(items) | Self::Tuple(items) | Self::Array(items) => items.iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TemplateExpression, TemplateLiteral};
    use crate::core::expression_operators::{BinaryOperator, UnaryOperator};
    use crate::core::{ParsedTemplate, Unsupported};

    struct ExpressionFixture;

    impl ExpressionFixture {
        fn parsed(text: &str) -> Result<String, Unsupported> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            operation
                .expression()
                .map(|expression| format!("{expression:?}"))
        }

        fn shape(text: &str) -> String {
            Self::parsed(text).expect("a supported template")
        }
    }

    #[test]
    fn binds_a_product_tighter_than_a_sum() {
        assert_eq!(
            ExpressionFixture::shape("{0} + {1} * 2"),
            format!(
                "{:?}",
                TemplateExpression::Binary(
                    BinaryOperator::Add,
                    Box::new(TemplateExpression::Placeholder(0)),
                    Box::new(TemplateExpression::Binary(
                        BinaryOperator::Multiply,
                        Box::new(TemplateExpression::Placeholder(1)),
                        Box::new(TemplateExpression::Literal(TemplateLiteral::Number("2"))),
                    )),
                )
            )
        );
    }

    #[test]
    fn binds_a_cast_tighter_than_a_division_and_looser_than_a_negation() {
        let shape = ExpressionFixture::shape("-{0} as f64 / {1}");
        let negated_cast = format!(
            "{:?}",
            TemplateExpression::Cast(
                Box::new(TemplateExpression::Unary(
                    UnaryOperator::Negate,
                    Box::new(TemplateExpression::Placeholder(0)),
                )),
                Some("f64"),
            )
        );
        assert!(shape.starts_with("Binary(Divide, "), "{shape}");
        assert!(shape.contains(&negated_cast), "{shape}");
    }

    #[test]
    fn reads_a_reference_under_each_side_of_a_comparison() {
        for text in ["&{0} == &{1}", "(&{0}) == (&{1})"] {
            let shape = ExpressionFixture::shape(text);
            assert!(shape.starts_with("Binary(Equal, "), "{text}: {shape}");
            assert_eq!(shape.matches("Reference").count(), 2, "{text}: {shape}");
        }
    }

    #[test]
    fn tells_an_assignment_from_a_comparison() {
        for (text, root) in [
            ("{0} = 1", "Assignment(None, "),
            ("{0} += 1", "Assignment(Some(Add), "),
            ("{0} <<= 1", "Assignment(Some(ShiftLeft), "),
            ("{0} == 1", "Binary(Equal, "),
            ("{0} <= 1", "Binary(LessOrEqual, "),
            ("{0} != 1", "Binary(NotEqual, "),
        ] {
            assert!(ExpressionFixture::shape(text).starts_with(root), "{text}");
        }
    }

    #[test]
    fn reads_calls_methods_macros_and_closures() {
        for (text, root) in [
            ("f({0})", "Call("),
            ("{0}.len()", "MethodCall("),
            ("{0}.parse::<{target}>()", "MethodCall("),
            ("{0}.{1}()", "MethodCall("),
            ("vec![{0}]", "Macro([\"vec\"])"),
            ("std::cfg!(unix)", "Macro([\"std\", \"cfg\"])"),
            ("(|x: i64| x + 1)({0})", "Call(Group(Closure("),
            ("<i64 as Default>::default()", "Call(Path([\"default\"])"),
            ("{{ ({0}, _) = (7, 0); true }}", "Block(["),
            ("({0}, 1).1", "Field(Tuple("),
            ("[{0}, 1][0]", "Index(Array("),
            ("{0}..10", "Binary(Range, "),
        ] {
            assert!(ExpressionFixture::shape(text).starts_with(root), "{text}");
        }
    }

    #[test]
    fn refuses_syntax_outside_the_subset() {
        for text in [
            "if {0} {{ 1 }} else {{ 2 }}",
            "match {0} {{ _ => 1 }}",
            "{{ let r = &mut {0}; *r }}",
            "{0}?",
            "return {0}",
            "{0}.{1} + 1",
            "{1}!({0})",
            "[{0}; 2]",
            "{0} +",
            "({0}",
            "",
        ] {
            assert_eq!(ExpressionFixture::parsed(text), Err(Unsupported), "{text}");
        }
    }

    #[test]
    fn names_the_operands_an_operator_reads() {
        let template = ParsedTemplate::parse("{0} += -{1}").expect("a valid template");
        let operation = template.operation();
        let expression = operation.expression().expect("a supported template");
        assert_eq!(
            expression
                .operator_operands()
                .iter()
                .map(|operand| format!("{operand:?}"))
                .collect::<Vec<_>>(),
            ["Unary(Negate, Placeholder(1))"]
        );
    }
}
