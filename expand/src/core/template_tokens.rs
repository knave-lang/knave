use super::expression_operators::OperatorToken;
use super::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported;

#[derive(Clone)]
pub(super) struct TemplateTokens<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    position: usize,
}

impl<'l, 't> TemplateTokens<'l, 't> {
    const OPENINGS: &'static str = "([{";
    const CLOSINGS: &'static str = ")]}";
    const GENERICS_START: &'static str = "<";
    const GENERICS_END: &'static str = ">";

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            position: 0,
        }
    }

    pub fn peek(&self, offset: usize) -> Option<Lexeme<'t>> {
        self.lexemes.get(self.position + offset).copied()
    }

    pub fn advance(&mut self, count: usize) {
        self.position += count;
    }

    pub fn eat(&mut self, lexeme: Lexeme) -> bool {
        let found = self.peek(0) == Some(lexeme);
        if found {
            self.advance(1);
        }
        found
    }

    pub fn expect(&mut self, lexeme: Lexeme) -> Result<(), Unsupported> {
        self.eat(lexeme).then_some(()).ok_or(Unsupported)
    }

    pub fn operator(&self) -> Option<(OperatorToken, usize)> {
        OperatorToken::read(self.lexemes.get(self.position..).unwrap_or_default())
    }

    pub fn take_group(&mut self) -> Result<&'l [Lexeme<'t>], Unsupported> {
        let start = self.position;
        let delimiters = self.peek(0).and_then(Self::delimiters).ok_or(Unsupported)?;
        let mut depth = 0_isize;
        while let Some(lexeme) = self.peek(0) {
            self.advance(1);
            depth += Self::nesting(lexeme, delimiters);
            if depth == 0 {
                return Ok(&self.lexemes[start..self.position]);
            }
        }
        Err(Unsupported)
    }

    fn delimiters(opening: Lexeme) -> Option<(&'static str, &'static str)> {
        match opening {
            Lexeme::Symbol(symbol) if Self::GENERICS_START.contains(symbol) => {
                Some((Self::GENERICS_START, Self::GENERICS_END))
            }
            Lexeme::Symbol(symbol) if Self::OPENINGS.contains(symbol) => {
                Some((Self::OPENINGS, Self::CLOSINGS))
            }
            _ => None,
        }
    }

    fn nesting(lexeme: Lexeme, (opens, closes): (&str, &str)) -> isize {
        match lexeme {
            Lexeme::Symbol(symbol) if opens.contains(symbol) => 1,
            Lexeme::Symbol(symbol) if closes.contains(symbol) => -1,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TemplateTokens, Unsupported};
    use crate::core::lexeme::Lexeme;
    use crate::core::template_lexer::TemplateLexer;

    struct TokensFixture;

    impl TokensFixture {
        fn after_group(text: &str) -> Result<Option<Lexeme<'_>>, Unsupported> {
            let lexemes = TemplateLexer::default().lex(text);
            let mut tokens = TemplateTokens::new(&lexemes);
            tokens.take_group()?;
            Ok(tokens.peek(0).map(|lexeme| match lexeme {
                Lexeme::Symbol(symbol) => Lexeme::Symbol(symbol),
                _ => Lexeme::Text,
            }))
        }
    }

    #[test]
    fn skips_a_nested_group() {
        assert_eq!(
            TokensFixture::after_group("(a, [b], {c}) + 1"),
            Ok(Some(Lexeme::Symbol('+')))
        );
        assert_eq!(
            TokensFixture::after_group("<Vec<i64>>()"),
            Ok(Some(Lexeme::Symbol('(')))
        );
    }

    #[test]
    fn refuses_an_unclosed_group_or_no_group() {
        assert_eq!(TokensFixture::after_group("(a"), Err(Unsupported));
        assert_eq!(TokensFixture::after_group("a"), Err(Unsupported));
    }

    #[test]
    fn eats_only_the_expected_lexeme() {
        let lexemes = TemplateLexer::default().lex("( x");
        let mut tokens = TemplateTokens::new(&lexemes);
        assert_eq!(tokens.expect(Lexeme::Symbol(')')), Err(Unsupported));
        assert_eq!(tokens.expect(Lexeme::Symbol('(')), Ok(()));
        assert_eq!(tokens.peek(0), Some(Lexeme::Word("x")));
    }
}
