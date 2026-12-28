use super::template_expression::TemplateExpression;

pub struct TupleTemplate;

impl TupleTemplate {
    pub fn places_only_arguments(expression: &TemplateExpression) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Tuple(parts) => {
                parts.iter().all(|part| part.placeholder().is_some())
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TupleTemplate;
    use crate::core::ParsedTemplate;

    struct TupleFixture;

    impl TupleFixture {
        fn places_only_arguments(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            (template.operation().expression()).is_ok_and(TupleTemplate::places_only_arguments)
        }
    }

    #[test]
    fn a_tuple_of_placeholders_places_only_arguments() {
        for text in ["({0}, {1})", "(({1}, ({0})))", "({0},)"] {
            assert!(TupleFixture::places_only_arguments(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_builds_or_borrows_places_more_than_arguments() {
        for text in ["{0}", "(&{0}, {1})", "({0}, 1)", "({0}, f({1}))", "[{0}]"] {
            assert!(!TupleFixture::places_only_arguments(text), "{text}");
        }
    }
}
