use super::template_expression::TemplateExpression;

pub struct SharedBorrow;

impl SharedBorrow {
    const SIGN: &'static str = "&";

    pub fn value_text(text: &str) -> &str {
        text.strip_prefix(Self::SIGN).unwrap_or(text)
    }

    pub fn value<'e, 't>(
        expression: &'e TemplateExpression<'t>,
    ) -> Option<&'e TemplateExpression<'t>> {
        match expression.unwrapped() {
            TemplateExpression::Reference {
                mutable: false,
                value,
            } => Some(value),
            _ => None,
        }
    }

    pub fn is_mutable(expression: &TemplateExpression) -> bool {
        matches!(
            expression.unwrapped(),
            TemplateExpression::Reference { mutable: true, .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::SharedBorrow;
    use crate::core::ParsedTemplate;

    struct BorrowFixture;

    impl BorrowFixture {
        fn shared_and_mutable(text: &str) -> (bool, bool) {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            (
                SharedBorrow::value(expression).is_some(),
                SharedBorrow::is_mutable(expression),
            )
        }
    }

    #[test]
    fn only_a_borrow_without_mut_is_shared() {
        for (text, expected) in [
            ("&[{0}]", (true, false)),
            ("(&[{0}])", (true, false)),
            ("&mut [{0}]", (false, true)),
            ("(&mut [{0}])", (false, true)),
            ("[{0}]", (false, false)),
        ] {
            assert_eq!(BorrowFixture::shared_and_mutable(text), expected, "{text}");
        }
    }

    #[test]
    fn the_value_text_is_what_follows_the_sign() {
        for (text, value) in [
            ("&[{0}]", "[{0}]"),
            ("&&[{0}]", "&[{0}]"),
            ("&mut [{0}]", "mut [{0}]"),
            ("\"hello\"", "\"hello\""),
        ] {
            assert_eq!(SharedBorrow::value_text(text), value);
        }
    }
}
