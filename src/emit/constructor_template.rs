use crate::core::{ParsedTemplate, TemplateExpression};

pub(super) struct ConstructorTemplate;

impl ConstructorTemplate {
    pub(super) fn matches(template: &str) -> bool {
        ParsedTemplate::parse(template)
            .expect("the expansion stage checked the template")
            .operation()
            .expression()
            .is_ok_and(Self::constructs)
    }

    fn constructs(expression: &TemplateExpression) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Placeholder(_) => true,
            TemplateExpression::Tuple(parts) => {
                parts.iter().all(|part| part.placeholder().is_some())
            }
            other => other
                .borrowed_items()
                .is_some_and(Self::are_arguments_in_order),
        }
    }

    fn are_arguments_in_order(items: &[TemplateExpression]) -> bool {
        items
            .iter()
            .enumerate()
            .all(|(position, item)| item.placeholder() == Some(position))
    }
}

#[cfg(test)]
mod tests {
    use super::ConstructorTemplate;

    #[test]
    fn a_template_of_delimiters_around_its_arguments_is_a_constructor() {
        for template in ["{0}", "({0})", "({0}, {1})", "&[{0}, ({1})]", "&[]"] {
            assert!(ConstructorTemplate::matches(template), "{template}");
        }
    }

    #[test]
    fn a_template_that_computes_nests_or_reorders_is_no_constructor() {
        for template in [
            "&{0}",
            "&mut [{0}]",
            "&[{0}, 1]",
            "&[{1}, {0}]",
            "&[{0}, {0}]",
            "({0}, 1)",
            "&[&[{0}]]",
            "[{0}]",
            "{0}({1})",
            "&[{0}] as &[{item}]",
        ] {
            assert!(!ConstructorTemplate::matches(template), "{template}");
        }
    }
}
