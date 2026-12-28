use super::template_expression::TemplateExpression;

pub struct StoredArguments<'e, 't> {
    expression: &'e TemplateExpression<'t>,
}

impl<'e, 't> StoredArguments<'e, 't> {
    const COLLECTING_MACRO: &'static str = "vec";

    pub fn of(expression: &'e TemplateExpression<'t>) -> Self {
        Self { expression }
    }

    pub fn contains(&self, argument: usize) -> bool {
        self.expression.any(&|node| {
            (Self::stored_in(node).iter()).any(|value| value.placeholder() == Some(argument))
        })
    }

    fn stored_in<'n>(node: &'n TemplateExpression<'t>) -> &'n [TemplateExpression<'t>] {
        match node {
            TemplateExpression::Tuple(values) | TemplateExpression::Array(values) => values,
            TemplateExpression::Macro(path, Ok(values)) if path[..] == [Self::COLLECTING_MACRO] => {
                values
            }
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StoredArguments;
    use crate::core::ParsedTemplate;

    struct StoredFixture;

    impl StoredFixture {
        fn stores(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            (template.operation().expression())
                .is_ok_and(|expression| StoredArguments::of(expression).contains(0))
        }
    }

    #[test]
    fn a_tuple_an_array_and_a_vector_store_their_arguments() {
        for text in ["({0}, 1)", "[{0}]", "vec![1, {0}]", "Box::new(({0},))"] {
            assert!(StoredFixture::stores(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_only_reads_an_argument_stores_none() {
        for text in [
            "{0}.len()",
            "({0}.len(), 1)",
            "println!(\"{{}}\", {0})",
            "vec![{1}]",
        ] {
            assert!(!StoredFixture::stores(text), "{text}");
        }
    }
}
