use super::placeholder_order::PlaceholderOrder;
use super::template::ParsedTemplate;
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

    pub fn arguments_written_in_place(template: &ParsedTemplate) -> Vec<usize> {
        if PlaceholderOrder::of(template).repeats_or_reorders_arguments() {
            return Vec::new();
        }
        (template.operation().expression())
            .map(|expression| Self::lone_arguments(&expression))
            .unwrap_or_default()
    }

    fn lone_arguments(expression: &TemplateExpression) -> Vec<usize> {
        match expression.unwrapped() {
            TemplateExpression::Tuple(parts) => parts.iter().flat_map(Self::lone_in_part).collect(),
            _ => Vec::new(),
        }
    }

    fn lone_in_part(part: &TemplateExpression) -> Vec<usize> {
        match part.placeholder() {
            Some(argument) => vec![argument],
            None => Self::lone_arguments(part),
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

        fn written_in_place(text: &str) -> Vec<usize> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            TupleTemplate::arguments_written_in_place(&template)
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

    #[test]
    fn an_argument_that_is_a_whole_element_at_any_depth_is_written_in_place() {
        for (text, arguments) in [
            ("({0}, {1})", vec![0, 1]),
            ("({0}, {1} + 1)", vec![0]),
            ("({0}.clone(), {1})", vec![1]),
            ("((({0}), 1), {1})", vec![0, 1]),
        ] {
            assert_eq!(TupleFixture::written_in_place(text), arguments, "{text}");
        }
    }

    #[test]
    fn a_turned_a_repeated_or_a_computed_argument_is_not_written_in_place() {
        for text in [
            "({1}, {0})",
            "({0}, {1} + {1})",
            "({0} + 1,)",
            "{0}",
            "vec![{0}]",
            "({0}, {1}).0",
        ] {
            assert!(TupleFixture::written_in_place(text).is_empty(), "{text}");
        }
    }
}
