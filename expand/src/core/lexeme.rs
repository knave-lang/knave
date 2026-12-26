#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lexeme<'t> {
    Argument(usize),
    Number(&'t str),
    Word(&'t str),
    Text,
    Character,
    Symbol(char),
}

impl Lexeme<'_> {
    const EXPRESSION_STARTS: &'static str = "([{,;=:>&";
    const EXPRESSION_START_WORDS: [&'static str; 3] = ["move", "return", "in"];
    const OPERAND_END_SYMBOLS: &'static str = ")]}?>";
    const WORDS_BEFORE_A_BLOCK: [&'static str; 5] = ["while", "in", "else", "unsafe", "const"];

    pub fn starts_expression(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::EXPRESSION_STARTS.contains(symbol),
            Self::Word(word) => Self::EXPRESSION_START_WORDS.contains(&word),
            Self::Argument(_) | Self::Number(_) | Self::Text | Self::Character => false,
        }
    }

    pub fn ends_operand(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::OPERAND_END_SYMBOLS.contains(symbol),
            Self::Word(word) => !Self::WORDS_BEFORE_A_BLOCK.contains(&word),
            Self::Argument(_) | Self::Number(_) | Self::Text | Self::Character => true,
        }
    }
}
