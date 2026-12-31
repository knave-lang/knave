mod delimiter_depth;
mod lexeme;
mod lexemes;
mod open_calls;
mod top_level_tokens;

use self::delimiter_depth::DelimiterDepth;
use self::open_calls::OpenCalls;
use self::top_level_tokens::TopLevelTokens;
use super::argument_start::ArgumentStart;

pub(in crate::emit) struct RustText<'a> {
    text: &'a str,
}

impl<'a> RustText<'a> {
    pub const ARGUMENT_ENDS: [char; 3] = [',', ')', ']'];

    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    pub fn has_top_level_operator(&self) -> bool {
        self.tokens().len() > 1
    }

    pub fn tokens(&self) -> Vec<&'a str> {
        TopLevelTokens::of(self.text)
    }

    pub fn closes_every_delimiter(&self) -> bool {
        DelimiterDepth::after(self.text).is_top_level()
    }

    pub(super) fn argument_starts(&self, marks: &[usize]) -> Vec<Option<ArgumentStart<'a>>> {
        let mut calls = OpenCalls::of(self.text);
        marks.iter().map(|mark| calls.advance_to(*mark)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::RustText;

    struct TextFixture;

    impl TextFixture {
        fn tokens(text: &str) -> Vec<&str> {
            RustText::new(text).tokens()
        }

        fn starts_an_argument(text: &str, mark: usize) -> bool {
            let starts = RustText::new(text).argument_starts(&[mark]);
            matches!(starts.as_slice(), [Some(_)])
        }
    }

    #[test]
    fn a_quote_character_is_one_token() {
        assert_eq!(TextFixture::tokens(r#"'"' == c"#), [r#"'"'"#, "==", "c"]);
    }

    #[test]
    fn an_escaped_quote_character_is_one_token() {
        assert_eq!(TextFixture::tokens(r#"'\"' == c"#), [r#"'\"'"#, "==", "c"]);
    }

    #[test]
    fn an_escaped_quote_does_not_close_a_string() {
        assert_eq!(
            TextFixture::tokens(r#""a \" b" + "\\" + c"#),
            [r#""a \" b""#, "+", r#""\\""#, "+", "c"]
        );
    }

    #[test]
    fn a_string_that_never_closes_reaches_the_end() {
        assert_eq!(
            TextFixture::tokens(r#"a + "b + c"#),
            ["a", "+", r#""b + c"#]
        );
    }

    #[test]
    fn a_lifetime_opens_no_literal() {
        assert_eq!(
            TextFixture::tokens("f::<&'static str>(x) + 1"),
            ["f::<&'static", "str>(x)", "+", "1"]
        );
    }

    #[test]
    fn a_lone_quote_at_the_end_opens_no_literal() {
        assert_eq!(TextFixture::tokens("x + y'"), ["x", "+", "y'"]);
    }

    #[test]
    fn a_range_splits_the_values_around_it() {
        assert_eq!(TextFixture::tokens("low..high"), ["low", "..", "high"]);
    }

    #[test]
    fn a_field_access_splits_nothing() {
        assert_eq!(TextFixture::tokens("pair.first"), ["pair.first"]);
    }

    #[test]
    fn a_space_or_a_range_inside_delimiters_splits_nothing() {
        assert_eq!(
            TextFixture::tokens("(a + b) * [c .. d][0] - { e }"),
            ["(a + b)", "*", "[c .. d][0]", "-", "{ e }"]
        );
    }

    #[test]
    fn a_closing_delimiter_that_nothing_opened_leaves_the_top_level() {
        assert_eq!(TextFixture::tokens(") + (a b"), [")", "+", "(a b"]);
    }

    #[test]
    fn two_tokens_hold_an_operator() {
        assert!(RustText::new("return total").has_top_level_operator());
        assert!(!RustText::new("total").has_top_level_operator());
    }

    #[test]
    fn a_text_closes_every_delimiter_outside_its_literals() {
        assert!(RustText::new("f(a[0], \"(\", '{')").closes_every_delimiter());
        assert!(!RustText::new("f(a[0], \")\"").closes_every_delimiter());
    }

    #[test]
    fn a_mark_at_the_end_of_the_text_has_an_argument_start() {
        let text = "print!(total,";
        assert!(TextFixture::starts_an_argument(text, text.len()));
    }

    #[test]
    fn a_mark_on_a_closing_delimiter_is_still_inside_the_call() {
        let text = "print!(total,)";
        assert!(TextFixture::starts_an_argument(text, text.len() - 1));
    }

    #[test]
    fn a_mark_on_an_opening_delimiter_is_still_outside_the_call() {
        assert!(!TextFixture::starts_an_argument("total,(a", 6));
    }

    #[test]
    fn a_mark_on_the_first_quote_of_a_literal_is_outside_the_literal() {
        assert!(TextFixture::starts_an_argument(r#"print!(a,"b,c")"#, 9));
    }

    #[test]
    fn a_mark_inside_a_literal_has_no_argument_start() {
        assert!(!TextFixture::starts_an_argument(r#"print!(a,"b,c")"#, 12));
    }

    #[test]
    fn a_mark_after_a_literal_that_never_closes_has_no_argument_start() {
        let text = r#"print!(a,"b,"#;
        assert!(!TextFixture::starts_an_argument(text, text.len()));
    }

    #[test]
    fn each_mark_has_its_own_argument_start() {
        let starts = RustText::new(r#"f(a,b) + g("c,",d)"#).argument_starts(&[4, 7, 14, 16]);
        let found: Vec<bool> = starts.iter().map(Option::is_some).collect();
        assert_eq!(found, [true, false, false, true]);
    }
}
