use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::pattern_bars::PatternBars;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MatchArm {
    Subject,
    Pattern(PatternBars),
    ValueStart,
    Value { ends_at_a_block: bool },
}

impl MatchArm {
    pub const START: Self = Self::Pattern(PatternBars {
        starts_the_pattern: false,
        separates_alternatives: false,
    });
    const BLOCK_END: Lexeme<'static> = Lexeme::Symbol('}');
    const BLOCK_START_SYMBOLS: &'static str = "{'";
    const BLOCK_START_WORDS: [&'static str; 7] =
        ["if", "match", "loop", "while", "for", "unsafe", "const"];
    const AFTER_A_BLOCK: [Lexeme<'static>; 3] = [
        Lexeme::Word("else"),
        Lexeme::Symbol('.'),
        Lexeme::Symbol('?'),
    ];

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>) -> Self {
        match self {
            Self::ValueStart => Self::Value {
                ends_at_a_block: Self::starts_a_block(lexeme),
            },
            Self::Value {
                ends_at_a_block: true,
            } if trail.follows(Self::BLOCK_END) && !Self::AFTER_A_BLOCK.contains(&lexeme) => {
                Self::START
            }
            _ => self,
        }
    }

    fn starts_a_block(lexeme: Lexeme<'_>) -> bool {
        match lexeme {
            Lexeme::Symbol(symbol) => Self::BLOCK_START_SYMBOLS.contains(symbol),
            Lexeme::Word(word) => Self::BLOCK_START_WORDS.contains(&word),
            _ => false,
        }
    }
}
