use super::lexeme::Lexeme;
use super::template_tokens::{TemplateTokens, Unsupported};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum NamedValue<'t> {
    Path(Vec<&'t str>),
    Macro(Vec<&'t str>),
}

pub(super) struct TemplatePaths;

impl TemplatePaths {
    const KEYWORDS: [&'static str; 28] = [
        "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "fn", "for",
        "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "ref", "return",
        "static", "struct", "unsafe", "use", "while", "yield",
    ];
    const PATH_SEPARATOR: Lexeme<'static> = Lexeme::Symbol(':');
    const GENERICS_START: Lexeme<'static> = Lexeme::Symbol('<');
    const MACRO: Lexeme<'static> = Lexeme::Symbol('!');
    const ASSIGNMENT: Lexeme<'static> = Lexeme::Symbol('=');
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const POINTER: Lexeme<'static> = Lexeme::Symbol('*');
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const CONSTANT: Lexeme<'static> = Lexeme::Word("const");

    pub fn named_value<'t>(
        tokens: &mut TemplateTokens<'_, 't>,
    ) -> Result<NamedValue<'t>, Unsupported> {
        Self::skip_qualified_type(tokens)?;
        let segments = Self::segments(tokens)?;
        if !Self::at_macro(tokens) {
            return Ok(NamedValue::Path(segments));
        }
        tokens.advance(1);
        Ok(NamedValue::Macro(segments))
    }

    pub fn cast_target<'t>(
        tokens: &mut TemplateTokens<'_, 't>,
    ) -> Result<Option<&'t str>, Unsupported> {
        let named = match tokens.peek(0) {
            Some(Lexeme::Word(name)) if !Self::continues_a_path(tokens, 1) => Some(name),
            _ => None,
        };
        Self::skip_type(tokens)?;
        Ok(named)
    }

    pub fn skip_turbofish(tokens: &mut TemplateTokens) -> Result<(), Unsupported> {
        if Self::at_path_separator(tokens) && tokens.peek(2) == Some(Self::GENERICS_START) {
            tokens.advance(2);
            tokens.take_group()?;
        }
        Ok(())
    }

    pub fn is_keyword(word: &str) -> bool {
        Self::KEYWORDS.contains(&word)
    }

    fn skip_qualified_type(tokens: &mut TemplateTokens) -> Result<(), Unsupported> {
        if tokens.peek(0) == Some(Self::GENERICS_START) {
            tokens.take_group()?;
            Self::separator(tokens)?;
        }
        Ok(())
    }

    fn segments<'t>(tokens: &mut TemplateTokens<'_, 't>) -> Result<Vec<&'t str>, Unsupported> {
        let mut segments = vec![Self::segment(tokens)?];
        loop {
            Self::skip_turbofish(tokens)?;
            if !Self::at_path_separator(tokens) {
                return Ok(segments);
            }
            Self::separator(tokens)?;
            segments.push(Self::segment(tokens)?);
        }
    }

    fn at_macro(tokens: &TemplateTokens) -> bool {
        tokens.peek(0) == Some(Self::MACRO) && tokens.peek(1) != Some(Self::ASSIGNMENT)
    }

    fn segment<'t>(tokens: &mut TemplateTokens<'_, 't>) -> Result<&'t str, Unsupported> {
        match tokens.peek(0) {
            Some(Lexeme::Word(word)) if !Self::is_keyword(word) => {
                tokens.advance(1);
                Ok(word)
            }
            _ => Err(Unsupported),
        }
    }

    fn separator(tokens: &mut TemplateTokens) -> Result<(), Unsupported> {
        tokens.expect(Self::PATH_SEPARATOR)?;
        tokens.expect(Self::PATH_SEPARATOR)
    }

    fn at_path_separator(tokens: &TemplateTokens) -> bool {
        tokens.peek(0) == Some(Self::PATH_SEPARATOR) && tokens.peek(1) == Some(Self::PATH_SEPARATOR)
    }

    fn skip_type(tokens: &mut TemplateTokens) -> Result<(), Unsupported> {
        match tokens.peek(0) {
            Some(Self::REFERENCE) => {
                tokens.advance(1);
                tokens.eat(Self::MUTABLE);
                Self::skip_type(tokens)
            }
            Some(Self::POINTER) => {
                tokens.advance(1);
                if !(tokens.eat(Self::CONSTANT) || tokens.eat(Self::MUTABLE)) {
                    return Err(Unsupported);
                }
                Self::skip_type(tokens)
            }
            Some(Lexeme::Word(_)) => Self::skip_path(tokens),
            _ => tokens.take_group().map(|_| ()),
        }
    }

    fn skip_path(tokens: &mut TemplateTokens) -> Result<(), Unsupported> {
        loop {
            match tokens.peek(0) {
                Some(Lexeme::Word(_)) => tokens.advance(1),
                _ => return Err(Unsupported),
            }
            if tokens.peek(0) == Some(Self::GENERICS_START) {
                tokens.take_group()?;
            }
            if !Self::at_path_separator(tokens) {
                return Ok(());
            }
            tokens.advance(2);
        }
    }

    fn continues_a_path(tokens: &TemplateTokens, offset: usize) -> bool {
        matches!(
            tokens.peek(offset),
            Some(Self::PATH_SEPARATOR | Self::GENERICS_START)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{NamedValue, TemplatePaths};
    use crate::core::lexeme::Lexeme;
    use crate::core::template_lexer::TemplateLexer;
    use crate::core::template_tokens::{TemplateTokens, Unsupported};

    struct TypesFixture;

    impl TypesFixture {
        fn cast(text: &str) -> Result<(Option<&str>, Option<Lexeme<'_>>), Unsupported> {
            let lexemes = TemplateLexer::default().lex(text);
            let mut tokens = TemplateTokens::new(&lexemes);
            let target = TemplatePaths::cast_target(&mut tokens)?;
            let next = tokens.peek(0).map(|lexeme| match lexeme {
                Lexeme::Symbol(symbol) => Lexeme::Symbol(symbol),
                _ => Lexeme::Text,
            });
            Ok((target.map(|_| "named"), next))
        }
    }

    #[test]
    fn names_a_cast_to_one_word() {
        assert_eq!(
            TypesFixture::cast("f64 / 2"),
            Ok((Some("named"), Some(Lexeme::Symbol('/'))))
        );
    }

    #[test]
    fn skips_a_composite_cast_target() {
        for text in [
            "*const u8 + 1",
            "&mut Vec<i64> + 1",
            "(i64) + 1",
            "std::num::Wrapping<u8> + 1",
        ] {
            assert_eq!(
                TypesFixture::cast(text),
                Ok((None, Some(Lexeme::Symbol('+')))),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_path_or_a_qualified_path() {
        for (text, value) in [
            ("i64::MAX", NamedValue::Path(vec!["i64", "MAX"])),
            ("None::<i64>", NamedValue::Path(vec!["None"])),
            (
                "<i64 as Default>::default",
                NamedValue::Path(vec!["default"]),
            ),
            (
                "std::mem::size_of::<i64>",
                NamedValue::Path(vec!["std", "mem", "size_of"]),
            ),
        ] {
            let lexemes = TemplateLexer::default().lex(text);
            let mut tokens = TemplateTokens::new(&lexemes);
            assert_eq!(TemplatePaths::named_value(&mut tokens), Ok(value), "{text}");
            assert_eq!(tokens.peek(0), None, "{text}");
        }
    }

    #[test]
    fn stops_at_the_arguments_of_a_macro() {
        let lexemes = TemplateLexer::default().lex("std::cfg!(unix)");
        let mut tokens = TemplateTokens::new(&lexemes);
        assert_eq!(
            TemplatePaths::named_value(&mut tokens),
            Ok(NamedValue::Macro(vec!["std", "cfg"]))
        );
        assert_eq!(tokens.peek(0), Some(Lexeme::Symbol('(')));
    }

    #[test]
    fn refuses_a_keyword_in_a_path() {
        let lexemes = TemplateLexer::default().lex("return");
        assert_eq!(
            TemplatePaths::named_value(&mut TemplateTokens::new(&lexemes)),
            Err(Unsupported)
        );
    }

    #[test]
    fn refuses_a_pointer_without_its_mutability() {
        assert_eq!(TypesFixture::cast("*u8"), Err(Unsupported));
    }
}
