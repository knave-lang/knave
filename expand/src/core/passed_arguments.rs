use super::template_expression::TemplateExpression;

pub struct PassedArguments<'e, 't> {
    expression: &'e TemplateExpression<'t>,
}

impl<'e, 't> PassedArguments<'e, 't> {
    pub fn of(expression: &'e TemplateExpression<'t>) -> Self {
        Self { expression }
    }

    pub fn contains(&self, argument: usize) -> bool {
        self.expression.any(&|node| match node {
            TemplateExpression::Call(_, passed) | TemplateExpression::MethodCall(_, passed) => {
                passed
                    .iter()
                    .any(|value| value.placeholder() == Some(argument))
            }
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::PassedArguments;
    use crate::core::ParsedTemplate;

    struct PassedFixture;

    impl PassedFixture {
        fn passes_first_argument(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            PassedArguments::of(expression).contains(0)
        }
    }

    #[test]
    fn contains_an_argument_that_a_call_or_a_method_call_passes() {
        for text in ["f({0})", "f({1}, ({0}))", "{1}.max({0})", "1 + f({0})"] {
            assert!(PassedFixture::passes_first_argument(text), "{text}");
        }
    }

    #[test]
    fn leaves_out_a_callee_a_receiver_an_operand_and_another_argument() {
        for text in ["{0}({1})", "{0}.max({1})", "{0} + 1", "f({1})", "f(&{0})"] {
            assert!(!PassedFixture::passes_first_argument(text), "{text}");
        }
    }
}
