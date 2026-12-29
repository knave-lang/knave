use crate::core::{ParsedTemplate, TemplateExpression, TupleTemplate};

pub(super) struct ConstructorTemplate<'t> {
    text: &'t str,
}

impl<'t> ConstructorTemplate<'t> {
    pub(super) fn of(text: &'t str) -> Option<Self> {
        ParsedTemplate::parse(text)
            .expect("the expansion stage checked the template")
            .operation()
            .expression()
            .is_ok_and(Self::constructs)
            .then_some(Self { text })
    }

    pub(super) fn of_tuple(text: &'t str, expression: &TemplateExpression) -> Option<Self> {
        TupleTemplate::places_only_arguments(expression).then_some(Self { text })
    }

    pub(super) fn text(&self) -> &'t str {
        self.text
    }

    fn constructs(expression: &TemplateExpression) -> bool {
        expression.placeholder().is_some()
            || TupleTemplate::places_only_arguments(expression)
            || expression
                .borrowed_items()
                .is_some_and(Self::are_arguments_in_order)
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
            assert!(ConstructorTemplate::of(template).is_some(), "{template}");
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
            assert!(ConstructorTemplate::of(template).is_none(), "{template}");
        }
    }
}
