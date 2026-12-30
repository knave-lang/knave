use super::argument_start::ArgumentStart;
use super::first_delimited::FirstDelimited;
use super::literal::Literal;
use super::nesting::{Depth, Nesting};
use super::open_calls::OpenCalls;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Associativity {
    Left,
    Associative,
    NonAssociative,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) struct RustOperator {
    symbol: &'static str,
    precedence: u8,
    associativity: Associativity,
}

impl RustOperator {
    const TABLE: [(&'static str, u8, Associativity); 24] = [
        ("=", 0, Associativity::NonAssociative),
        ("+=", 0, Associativity::NonAssociative),
        ("-=", 0, Associativity::NonAssociative),
        ("*=", 0, Associativity::NonAssociative),
        ("/=", 0, Associativity::NonAssociative),
        ("%=", 0, Associativity::NonAssociative),
        ("||", 1, Associativity::Associative),
        ("&&", 2, Associativity::Associative),
        ("==", 3, Associativity::NonAssociative),
        ("!=", 3, Associativity::NonAssociative),
        ("<", 3, Associativity::NonAssociative),
        (">", 3, Associativity::NonAssociative),
        ("<=", 3, Associativity::NonAssociative),
        (">=", 3, Associativity::NonAssociative),
        ("|", 4, Associativity::Left),
        ("^", 5, Associativity::Left),
        ("&", 6, Associativity::Left),
        ("<<", 7, Associativity::Left),
        (">>", 7, Associativity::Left),
        ("+", 8, Associativity::Left),
        ("-", 8, Associativity::Left),
        ("*", 9, Associativity::Left),
        ("/", 9, Associativity::Left),
        ("%", 9, Associativity::Left),
    ];

    pub fn and() -> Self {
        Self::at("&&").expect("the table holds and")
    }

    pub fn or() -> Self {
        Self::at("||").expect("the table holds or")
    }

    pub fn symbol(self) -> &'static str {
        self.symbol
    }

    pub fn at(token: &str) -> Option<Self> {
        Self::TABLE
            .iter()
            .find(|(symbol, ..)| *symbol == token)
            .map(|(symbol, precedence, associativity)| Self {
                symbol,
                precedence: *precedence,
                associativity: *associativity,
            })
    }

    pub fn outermost(text: &str) -> Option<Self> {
        RustText::new(text)
            .tokens()
            .into_iter()
            .filter_map(Self::at)
            .min_by_key(|operator| operator.precedence)
    }

    pub fn needs_parentheses(self, outer: Self, side: Side) -> bool {
        if self.precedence > outer.precedence {
            return false;
        }
        if self.precedence < outer.precedence {
            return true;
        }
        match outer.associativity {
            Associativity::Associative => false,
            Associativity::Left => side == Side::Right,
            Associativity::NonAssociative => true,
        }
    }
}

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
        TokenScanner::scan(self.text, Depth::default()).tokens
    }

    pub fn closes_every_delimiter(&self) -> bool {
        TokenScanner::scan(self.text, Depth::default())
            .nesting
            .depth()
            == 0
    }

    pub(super) fn first_delimited_end(&self) -> Option<usize> {
        TokenScanner::scan(self.text, FirstDelimited::default())
            .nesting
            .end()
    }

    pub(super) fn argument_starts(&self, marks: &[usize]) -> Vec<Option<ArgumentStart<'a>>> {
        TokenScanner::scan(self.text, OpenCalls::marking(marks))
            .nesting
            .into_starts()
    }
}

struct TokenScanner<'a, N> {
    text: &'a str,
    tokens: Vec<&'a str>,
    start: Option<usize>,
    nesting: N,
    literal: Literal,
    literal_start: usize,
    escaped: bool,
}

impl<'a, N: Nesting<'a>> TokenScanner<'a, N> {
    const QUOTE_LENGTH: usize = 1;

    fn scan(text: &'a str, nesting: N) -> Self {
        Self {
            text,
            tokens: Vec::new(),
            start: None,
            nesting,
            literal: Literal::Outside,
            literal_start: 0,
            escaped: false,
        }
        .run()
    }

    fn run(mut self) -> Self {
        let text = self.text;
        let mut characters = text.char_indices().peekable();
        while let Some((position, character)) = characters.next() {
            self.nesting.reach(text, position, self.literal);
            if self.consume_literal(position, character) {
                continue;
            }
            if self.consume_range(position, character, &mut characters) {
                continue;
            }
            if self.consume_delimiter(position, character) {
                continue;
            }
            if character.is_whitespace() && self.nesting.depth() == 0 {
                self.flush(position);
            } else {
                self.start.get_or_insert(position);
            }
        }
        self.flush(text.len());
        self.nesting.reach(text, text.len(), self.literal);
        self
    }

    fn consume_literal(&mut self, position: usize, character: char) -> bool {
        if self.literal == Literal::Outside {
            return false;
        }
        if self.escaped {
            self.escaped = false;
        } else if character == '\\' {
            self.escaped = true;
        } else if self.literal.closes(character) {
            self.close_literal(position);
        }
        true
    }

    fn close_literal(&mut self, end: usize) {
        if self.literal == Literal::String {
            self.nesting
                .hold_text(&self.text[self.literal_start + 1..end]);
        }
        self.literal = Literal::Outside;
    }

    fn opens_character(&self, position: usize) -> bool {
        let after_quote = &self.text[position + Self::QUOTE_LENGTH..];
        after_quote.starts_with('\\') || after_quote.chars().nth(1) == Some('\'')
    }

    fn consume_range(
        &mut self,
        position: usize,
        character: char,
        characters: &mut std::iter::Peekable<std::str::CharIndices<'a>>,
    ) -> bool {
        if character != '.' || self.nesting.depth() != 0 {
            return false;
        }
        if characters.peek().is_none_or(|(_, next)| *next != '.') {
            return false;
        }
        self.flush(position);
        characters.next();
        self.tokens.push("..");
        true
    }

    fn consume_delimiter(&mut self, position: usize, character: char) -> bool {
        match character {
            '"' => {
                self.literal = Literal::String;
                self.literal_start = position;
            }
            '\'' if self.opens_character(position) => self.literal = Literal::Character,
            '(' => self.nesting.open(Some(&self.text[..position])),
            '[' | '{' => self.nesting.open(None),
            ')' | ']' | '}' => self.nesting.close(),
            ',' => {
                self.nesting.count_argument();
                return false;
            }
            _ => return false,
        }
        self.start.get_or_insert(position);
        true
    }

    fn flush(&mut self, position: usize) {
        if let Some(start) = self.start.take() {
            self.tokens.push(&self.text[start..position]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RustOperator, RustText, Side};

    struct TokenCase;

    impl TokenCase {
        fn tokens(text: &str) -> Vec<&str> {
            RustText::new(text).tokens()
        }
    }

    #[test]
    fn a_quote_character_is_one_token() {
        assert_eq!(TokenCase::tokens(r#"'"' == c"#), [r#"'"'"#, "==", "c"]);
    }

    #[test]
    fn an_escaped_quote_character_is_one_token() {
        assert_eq!(TokenCase::tokens(r#"'\"' == c"#), [r#"'\"'"#, "==", "c"]);
    }

    #[test]
    fn a_lifetime_opens_no_literal() {
        assert_eq!(
            TokenCase::tokens("f::<&'static str>(x) + 1"),
            ["f::<&'static", "str>(x)", "+", "1"]
        );
    }

    #[test]
    fn a_lone_quote_at_the_end_opens_no_literal() {
        assert_eq!(TokenCase::tokens("x + y'"), ["x", "+", "y'"]);
    }

    #[test]
    fn a_range_splits_the_values_around_it() {
        assert_eq!(TokenCase::tokens("low..high"), ["low", "..", "high"]);
    }

    #[test]
    fn two_tokens_hold_an_operator() {
        assert!(RustText::new("return total").has_top_level_operator());
        assert!(!RustText::new("total").has_top_level_operator());
    }

    #[test]
    fn a_mark_at_the_end_of_the_text_has_an_argument_start() {
        let text = "print!(total,";
        let starts = RustText::new(text).argument_starts(&[text.len()]);
        assert!(matches!(starts.as_slice(), [Some(_)]));
    }

    #[test]
    fn a_comparison_of_a_comparison_needs_parentheses() {
        let equals = RustOperator::at("==").expect("the table holds the operator");
        assert!(equals.needs_parentheses(equals, Side::Left));
        assert!(equals.needs_parentheses(equals, Side::Right));
    }

    #[test]
    fn a_mark_on_a_closing_delimiter_is_still_inside_the_call() {
        let text = "print!(total,)";
        let starts = RustText::new(text).argument_starts(&[text.len() - 1]);
        assert!(matches!(starts.as_slice(), [Some(_)]));
    }

    #[test]
    fn the_operator_that_binds_least_is_outermost() {
        let outermost = RustOperator::outermost("a * b + c").map(RustOperator::symbol);
        assert_eq!(outermost, Some("+"));
    }
}
