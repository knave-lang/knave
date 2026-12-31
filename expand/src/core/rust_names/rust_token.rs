use crate::core::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RustToken<'t> {
    Lexeme(Lexeme<'t>),
    PathSeparator,
    Range,
    Arrow,
}

impl<'t> RustToken<'t> {
    const COLON: Lexeme<'static> = Lexeme::Symbol(':');
    const DOT: Lexeme<'static> = Lexeme::Symbol('.');
    const ARROW_SHAFTS: [Lexeme<'static>; 2] = [Lexeme::Symbol('-'), Lexeme::Symbol('=')];
    const ARROW_HEAD: Lexeme<'static> = Lexeme::Symbol('>');

    pub fn all_of(lexemes: &[Lexeme<'t>]) -> Vec<Self> {
        let mut tokens = Vec::new();
        let mut rest = lexemes;
        while let Some((token, length)) = Self::first_of(rest) {
            tokens.push(token);
            rest = &rest[length..];
        }
        tokens
    }

    fn first_of(lexemes: &[Lexeme<'t>]) -> Option<(Self, usize)> {
        let first = Self::Lexeme(*lexemes.first()?);
        Some(match lexemes {
            [Self::COLON, Self::COLON, Self::COLON, ..] => (first, 1),
            [Self::COLON, Self::COLON, ..] => (Self::PathSeparator, 2),
            [Self::DOT, Self::DOT, ..] => (Self::Range, 2),
            [shaft, Self::ARROW_HEAD, ..] if Self::ARROW_SHAFTS.contains(shaft) => (Self::Arrow, 2),
            _ => (first, 1),
        })
    }

    pub fn is_symbol(self, symbol: char) -> bool {
        self == Self::Lexeme(Lexeme::Symbol(symbol))
    }

    pub fn word(self) -> Option<&'t str> {
        match self {
            Self::Lexeme(Lexeme::Word(word)) => Some(word),
            _ => None,
        }
    }
}
