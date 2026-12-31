use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;

pub struct OwnedTextLiteral<'t> {
    literal: &'t str,
    code: &'t str,
}

impl<'t> OwnedTextLiteral<'t> {
    const CONVERSION: &'static str = ".to_string()";

    pub fn of(template: &'t ParsedTemplate) -> Option<Self> {
        let [Piece::Literal(code)] = template.pieces() else {
            return None;
        };
        let literal = template.text().strip_suffix(Self::CONVERSION)?;
        let code = code.strip_suffix(Self::CONVERSION)?;
        Self::is_one_text_literal(literal).then_some(Self { literal, code })
    }

    pub fn literal(&self) -> &'t str {
        self.literal
    }

    pub fn code(&self) -> &'t str {
        self.code
    }

    fn is_one_text_literal(code: &str) -> bool {
        let mut lexer = TemplateLexer::default();
        lexer.lex(code) == [Lexeme::Text] && lexer.in_code()
    }
}

#[cfg(test)]
mod tests {
    use super::OwnedTextLiteral;
    use crate::core::ParsedTemplate;

    struct LiteralFixture;

    impl LiteralFixture {
        fn literal(text: &str) -> Option<String> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            OwnedTextLiteral::of(&template).map(|owned| owned.literal().to_string())
        }
    }

    #[test]
    fn finds_the_literal_that_an_owned_conversion_takes() {
        for (text, literal) in [
            ("\"a\".to_string()", "\"a\""),
            ("\"a \\\" b\".to_string()", "\"a \\\" b\""),
            ("\"{{a}}\".to_string()", "\"{{a}}\""),
            ("r#\"a\"#.to_string()", "r#\"a\"#"),
        ] {
            assert_eq!(
                LiteralFixture::literal(text).as_deref(),
                Some(literal),
                "{text}"
            );
        }
    }

    #[test]
    fn the_code_of_a_literal_has_the_braces_that_rust_reads() {
        let template = ParsedTemplate::parse("\"{{a}}\".to_string()").expect("a valid template");
        let owned = OwnedTextLiteral::of(&template).expect("an owned literal");
        assert_eq!(owned.code(), "\"{a}\"");
    }

    #[test]
    fn finds_no_literal_in_any_other_template() {
        for text in [
            "{0}.to_string()",
            "\"a\"",
            "\"a\".to_owned()",
            "format!(\"a\").to_string()",
            "\"a\".trim().to_string()",
            "\"a\" .to_string()x",
            "\"a.to_string()",
        ] {
            assert_eq!(LiteralFixture::literal(text), None, "{text}");
        }
    }
}
