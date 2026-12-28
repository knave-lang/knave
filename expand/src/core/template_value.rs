use super::expression_operators::UnaryOperator;
use super::template_expression::TemplateExpression;

pub struct TemplateValue<'e, 't> {
    root: &'e TemplateExpression<'t>,
}

impl<'e, 't> TemplateValue<'e, 't> {
    pub fn of(expression: &'e TemplateExpression<'t>) -> Self {
        Self {
            root: expression.unwrapped(),
        }
    }

    pub fn is_built(&self) -> bool {
        match self.root {
            TemplateExpression::Unary(operator, _) => *operator != UnaryOperator::Dereference,
            TemplateExpression::Binary(..)
            | TemplateExpression::Cast(..)
            | TemplateExpression::Call(..)
            | TemplateExpression::MethodCall(..)
            | TemplateExpression::Macro(..)
            | TemplateExpression::Tuple(_)
            | TemplateExpression::Array(_)
            | TemplateExpression::Repeat(..) => true,
            TemplateExpression::Group(_)
            | TemplateExpression::Placeholder(_)
            | TemplateExpression::Literal(_)
            | TemplateExpression::Path(_)
            | TemplateExpression::Reference { .. }
            | TemplateExpression::Field(_)
            | TemplateExpression::Index(..)
            | TemplateExpression::Block(_)
            | TemplateExpression::Closure(_)
            | TemplateExpression::Assignment(..)
            | TemplateExpression::Let(_)
            | TemplateExpression::If(..)
            | TemplateExpression::Match(..)
            | TemplateExpression::Exit(_) => false,
        }
    }

    pub fn any_part(&self, matches: &impl Fn(&TemplateExpression) -> bool) -> bool {
        matches(self.root) || self.parts().iter().any(|part| part.any_part(matches))
    }

    fn parts(&self) -> Vec<Self> {
        match self.root {
            TemplateExpression::Group(_)
            | TemplateExpression::Unary(..)
            | TemplateExpression::Binary(..)
            | TemplateExpression::Cast(..)
            | TemplateExpression::Call(..)
            | TemplateExpression::MethodCall(..)
            | TemplateExpression::Macro(..)
            | TemplateExpression::Tuple(_)
            | TemplateExpression::Array(_)
            | TemplateExpression::Repeat(..)
            | TemplateExpression::Placeholder(_)
            | TemplateExpression::Literal(_)
            | TemplateExpression::Path(_)
            | TemplateExpression::Reference { .. }
            | TemplateExpression::Field(_)
            | TemplateExpression::Index(..) => {
                self.root.children().into_iter().map(Self::of).collect()
            }
            TemplateExpression::Block(_)
            | TemplateExpression::Closure(_)
            | TemplateExpression::Assignment(..)
            | TemplateExpression::Let(_)
            | TemplateExpression::If(..)
            | TemplateExpression::Match(..)
            | TemplateExpression::Exit(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateValue;
    use crate::core::{ParsedTemplate, TemplateExpression};

    struct ValueFixture;

    impl ValueFixture {
        fn is_built(text: &str) -> bool {
            Self::answer(text, |value| value.is_built())
        }

        fn holds_the_first_argument(text: &str) -> bool {
            Self::answer(text, |value| {
                value.any_part(&|part| *part == TemplateExpression::Placeholder(0))
            })
        }

        fn answer(text: &str, question: impl Fn(&TemplateValue) -> bool) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            question(&TemplateValue::of(expression))
        }
    }

    #[test]
    fn a_template_builds_a_value_only_when_its_root_does() {
        for (text, builds) in [
            ("{0}.len()", true),
            ("f({0})", true),
            ("vec![{0}]", true),
            ("{0} + 1", true),
            ("-{0}", true),
            ("!{0}", true),
            ("{0} as i64", true),
            ("({0}, 1)", true),
            ("[{0}, 1]", true),
            ("[{0}; 2]", true),
            ("(({0} + 1))", true),
            ("{0}", false),
            ("({0})", false),
            ("7", false),
            ("i64::MAX", false),
            ("&{0}", false),
            ("*{0}", false),
            ("*{0}.get(0).unwrap()", false),
            ("{0}.name", false),
            ("({0}.last().unwrap().name)", false),
            ("{0}[0]", false),
            ("{{ {0}.len() }}", false),
            ("|| {0}", false),
            ("{0} = 1", false),
            ("if {0} {{ 1 }} else {{ 2 }}", false),
            ("match {0} {{ _ => 1 }}", false),
        ] {
            assert_eq!(ValueFixture::is_built(text), builds, "{text}");
        }
    }

    #[test]
    fn a_value_has_the_operands_of_its_root_as_parts_and_no_statement() {
        for (text, is_part) in [
            ("({0}.name)", true),
            ("[-{0} as i64, 1][0]", true),
            ("(&{0}, 1)", true),
            ("Some({0} + 1)", true),
            ("[{0}; 2]", true),
            ("7", false),
            ("{{ {0}; 7 }}", false),
            ("|| {0}", false),
            ("{1} = {0}", false),
            ("if {0} {{ 1 }} else {{ 1 }}", false),
            ("match {0} {{ _ => 1 }}", false),
        ] {
            assert_eq!(
                ValueFixture::holds_the_first_argument(text),
                is_part,
                "{text}"
            );
        }
    }
}
