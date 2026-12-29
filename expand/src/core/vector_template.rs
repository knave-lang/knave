use super::template_expression::TemplateExpression;

pub struct VectorTemplate;

impl VectorTemplate {
    pub fn lists_only_arguments(expression: &TemplateExpression) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Macro(path, Ok(items)) => {
                path.as_slice() == ["vec"] && items.iter().all(|item| item.placeholder().is_some())
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::VectorTemplate;
    use crate::core::ParsedTemplate;

    struct VectorFixture;

    impl VectorFixture {
        fn lists_only_arguments(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            (template.operation().expression()).is_ok_and(VectorTemplate::lists_only_arguments)
        }
    }

    #[test]
    fn a_vector_of_placeholders_lists_only_arguments() {
        for text in ["vec![{0}]", "vec![{0}, ({1})]", "(vec![{1}, {0}])"] {
            assert!(VectorFixture::lists_only_arguments(text), "{text}");
        }
    }

    #[test]
    fn another_macro_or_a_built_item_lists_more_than_arguments() {
        for text in ["[{0}]", "list![{0}]", "vec![{0}, 1]", "vec![f({0})]", "{0}"] {
            assert!(!VectorFixture::lists_only_arguments(text), "{text}");
        }
    }
}
