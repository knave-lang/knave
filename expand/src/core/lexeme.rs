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
    const BLOCK_EXPRESSION_STARTS: &'static str = "{'";
    const BLOCK_EXPRESSION_START_WORDS: [&'static str; 8] = [
        "if", "match", "unsafe", "loop", "while", "for", "async", "const",
    ];
    const OPERAND_END_SYMBOLS: &'static str = ")]}?.";
    const KEYWORDS_THAT_END_AN_OPERAND: [&'static str; 7] =
        ["self", "Self", "super", "crate", "true", "false", "await"];
    const OTHER_KEYWORDS: [&'static str; 45] = [
        "abstract", "as", "async", "become", "box", "break", "const", "continue", "do", "dyn",
        "else", "enum", "extern", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop",
        "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return",
        "static", "struct", "trait", "try", "type", "typeof", "unsafe", "unsized", "use",
        "virtual", "where", "while", "yield",
    ];

    pub fn is_a_whole_operand_keyword(word: &str) -> bool {
        Self::KEYWORDS_THAT_END_AN_OPERAND.contains(&word)
    }

    pub fn is_a_name(self) -> bool {
        matches!(self, Self::Word(_) | Self::Name) && self.ends_operand()
    }

    pub fn starts_a_block_expression(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::BLOCK_EXPRESSION_STARTS.contains(symbol),
            Self::Word(word) => Self::BLOCK_EXPRESSION_START_WORDS.contains(&word),
            Self::Argument(_) | Self::Name | Self::Number(_) | Self::Text | Self::Character => {
                false
            }
        }
    }

    pub fn ends_operand(self) -> bool {
        match self {
            Self::Symbol(symbol) => Self::OPERAND_END_SYMBOLS.contains(symbol),
            Self::Word(word) => !Self::OTHER_KEYWORDS.contains(&word),
            Self::Argument(_) | Self::Name | Self::Number(_) | Self::Text | Self::Character => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lexeme;

    #[test]
    fn a_keyword_ends_an_operand_only_if_it_is_a_value_or_a_path() {
        let ending: Vec<&str> = "abstract as async await become box break const continue crate do \
             dyn else enum extern false final fn for gen if impl in let loop macro match mod move \
             mut override priv pub ref return Self self static struct super trait true try type \
             typeof unsafe unsized use virtual where while yield"
            .split_whitespace()
            .filter(|keyword| Lexeme::Word(keyword).ends_operand())
            .collect();
        assert_eq!(
            ending,
            ["await", "crate", "false", "Self", "self", "super", "true"]
        );
    }

    #[test]
    fn a_word_that_is_no_keyword_ends_an_operand() {
        for word in ["steps", "raw", "union", "_"] {
            assert!(Lexeme::Word(word).ends_operand(), "{word}");
            assert!(!Lexeme::is_a_whole_operand_keyword(word), "{word}");
        }
    }
}
