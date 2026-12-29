#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lexeme<'t> {
    Argument(usize),
    Name,
    Number(&'t str),
    Word(&'t str),
    Text,
    Character,
    Symbol(char),
}

impl Lexeme<'_> {
    const EXPRESSION_STARTS: &'static str = "([{,;=:>&";
    const EXPRESSION_START_WORDS: [&'static str; 4] = ["async", "move", "return", "in"];
    const BLOCK_EXPRESSION_STARTS: &'static str = "{'";
    const BLOCK_EXPRESSION_START_WORDS: [&'static str; 8] = [
        "if", "match", "unsafe", "loop", "while", "for", "async", "const",
    ];
    const OPERAND_END_SYMBOLS: &'static str = ")]}?.";
    const WORDS_BEFORE_AN_OPERAND: [&'static str; 11] = [
        "while", "in", "if", "match", "else", "unsafe", "const", "async", "move", "mut", "return",
    ];

    pub fn starts_a_block_expression(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::BLOCK_EXPRESSION_STARTS.contains(symbol),
            Self::Word(word) => Self::BLOCK_EXPRESSION_START_WORDS.contains(&word),
            Self::Argument(_) | Self::Name | Self::Number(_) | Self::Text | Self::Character => {
                false
            }
        }
    }

    pub fn starts_expression(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::EXPRESSION_STARTS.contains(symbol),
            Self::Word(word) => Self::EXPRESSION_START_WORDS.contains(&word),
            Self::Argument(_) | Self::Name | Self::Number(_) | Self::Text | Self::Character => {
                false
            }
        }
    }

    pub fn ends_operand(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::OPERAND_END_SYMBOLS.contains(symbol),
            Self::Word(word) => !Self::WORDS_BEFORE_AN_OPERAND.contains(&word),
            Self::Argument(_) | Self::Name | Self::Number(_) | Self::Text | Self::Character => true,
        }
    }
}
