use crate::core::{
    Access, ParsedTemplate, Piece, PlaceholderOrder, SharedBorrow, TemplateExpression,
    TemplateValue,
};

pub(super) struct StandaloneText<'t> {
    parsed: &'t ParsedTemplate,
}

impl<'t> StandaloneText<'t> {
    pub(super) fn new(parsed: &'t ParsedTemplate) -> Self {
        Self { parsed }
    }

    pub(super) fn lends_no_argument(&self) -> bool {
        !PlaceholderOrder::of(self.parsed).repeats_or_reorders_arguments()
            && !self.parsed.pieces().iter().any(Self::is_marked)
            && self.is_a_literal_or_borrows_a_new_value()
    }

    fn is_marked(piece: &Piece) -> bool {
        match piece {
            Piece::Placeholder {
                access, conversion, ..
            } => *access != Access::Passed || conversion.is_some(),
            Piece::FormatPlaceholder { .. } => true,
            Piece::Literal(_)
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. } => false,
        }
    }

    fn is_a_literal_or_borrows_a_new_value(&self) -> bool {
        let operation = self.parsed.operation();
        operation.expression().is_ok_and(|expression| {
            self.is_a_literal(expression)
                || SharedBorrow::value(expression).is_some_and(|value| self.is_new_and_whole(value))
        })
    }

    fn is_a_literal(&self, expression: &TemplateExpression) -> bool {
        matches!(expression.unwrapped(), TemplateExpression::Literal(_))
            && self.lists_every_argument(expression)
    }

    fn is_new_and_whole(&self, value: &TemplateExpression) -> bool {
        self.lists_every_argument(value)
            && Self::is_new(value)
            && !Self::lists_a_mutable_borrow(value)
    }

    fn lists_a_mutable_borrow(value: &TemplateExpression) -> bool {
        match value.unwrapped() {
            TemplateExpression::Array(parts) | TemplateExpression::Tuple(parts) => {
                parts.iter().any(Self::lists_a_mutable_borrow)
            }
            _ => {
                SharedBorrow::is_mutable(value)
                    || SharedBorrow::value(value).is_some_and(Self::lists_a_mutable_borrow)
            }
        }
    }

    fn lists_every_argument(&self, value: &TemplateExpression) -> bool {
        Self::listed_arguments(value) == self.parsed.placeholders().count()
    }

    fn listed_arguments(value: &TemplateExpression) -> usize {
        match value.unwrapped() {
            TemplateExpression::Placeholder(_) => 1,
            TemplateExpression::Array(parts) | TemplateExpression::Tuple(parts) => {
                parts.iter().map(Self::listed_arguments).sum()
            }
            _ => 0,
        }
    }

    fn is_new(value: &TemplateExpression) -> bool {
        match value.unwrapped() {
            TemplateExpression::Array(parts) | TemplateExpression::Tuple(parts)
                if Self::listed_arguments(value) > 0 =>
            {
                parts.iter().all(Self::is_new_part)
            }
            _ => TemplateValue::of(value).is_built(),
        }
    }

    fn is_new_part(part: &TemplateExpression) -> bool {
        match part.unwrapped() {
            TemplateExpression::Placeholder(_) | TemplateExpression::Literal(_) => true,
            _ => Self::is_new(SharedBorrow::value(part).unwrap_or(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StandaloneText;
    use crate::core::ParsedTemplate;

    struct TextFixture;

    impl TextFixture {
        fn assert_each_lends_no_argument(texts: &[&str], expected: bool) {
            for text in texts {
                let parsed = ParsedTemplate::parse(text).expect("a valid template");
                let answer = StandaloneText::new(&parsed).lends_no_argument();
                assert_eq!(answer, expected, "{text}");
            }
        }
    }

    #[test]
    fn a_text_that_only_lists_its_arguments_lends_none() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "&[{0}]",
                "&[({0}), {1}]",
                "&({0}, {1})",
                "(&({0},))",
                "&[[{0}, {1}], [{2}, 0]]",
                "&({0}, [1, ({1}, 'a')], \"b\")",
                "&[{0}, String::new(), &String::new(), 1 + 2]",
                "&[[i64::MAX], [{0}]]",
            ],
            true,
        );
    }

    #[test]
    fn a_literal_or_a_new_value_without_arguments_lends_none() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "\"hello\"",
                "(7)",
                "&[]",
                "&()",
                "&[i64::MAX]",
                "&String::new()",
                "&\"a\".to_uppercase()",
                "&vec![1, 2]",
                "&(1 + 2)",
                "&(1 as u8)",
                "&<{a}>::default()",
            ],
            true,
        );
    }

    #[test]
    fn an_argument_outside_an_array_or_a_tuple_may_be_lent() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "{0}",
                "&{0}",
                "&{0}.trim()",
                "&{0}.to_uppercase()",
                "&str::trim({0})",
                "&vec![{0}]",
                "&stringify!({0})",
                "&({0} + 1)",
                "&-{0}",
                "&({0} as u8)",
                "&{0}[1..]",
                "&{0}.name",
                "&{{ {0} }}",
                "&f({{ {0} }})",
                "\"{0}\"",
            ],
            false,
        );
    }

    #[test]
    fn an_argument_inside_another_part_may_be_lent() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "&[{0}.trim()]",
                "&[str::trim({0})]",
                "&[vec![{0}]]",
                "&[{0} + 1]",
                "&[{0} as u8]",
                "&[{0}[1]]",
                "&[{0}.name]",
                "&[{{ {0} }}]",
                "&[&{0}]",
                "&[&[{0}]]",
                "&({0}, {1}.trim())",
                "&[\"{0}\"]",
            ],
            false,
        );
    }

    #[test]
    fn a_text_that_borrows_mutably_is_no_shared_borrow() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "&mut [{0}]",
                "(&mut String::new())",
                "&[{0}, &mut String::new()]",
                "&({0}, [&mut String::new()])",
                "&[&mut 1]",
                "&[1, &mut 1]",
                "&[(&[&mut 1], 2)]",
            ],
            false,
        );
    }

    #[test]
    fn a_marked_argument_may_be_lent() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "&[{&0}]",
                "&[{owned 0}]",
                "&[{index 0}]",
                "&format!(\"{format 0}\")",
            ],
            false,
        );
    }

    #[test]
    fn an_argument_used_twice_or_out_of_order_needs_a_temporary() {
        TextFixture::assert_each_lends_no_argument(&["&[{0}, {0}]", "&[{1}, {0}]"], false);
    }

    #[test]
    fn a_text_that_builds_no_value_of_its_own_may_lend_another() {
        TextFixture::assert_each_lends_no_argument(
            &[
                "NAME",
                "&NAME",
                "[1, 2]",
                "&[{0}, NAME]",
                "&[{0}, &NAME]",
                "&[1; 2]",
            ],
            false,
        );
    }
}
