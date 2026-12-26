use super::lexeme::Lexeme;

#[derive(Clone, Copy)]
pub(super) struct LexemeContext<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    position: usize,
}

impl<'l, 't> LexemeContext<'l, 't> {
    const OPERAND_STARTS: &'static str = "([{,;=:|&+-*/%!<^";
    const WORDS_BEFORE_AN_OPERAND: [&'static str; 7] =
        ["break", "if", "in", "match", "return", "unsafe", "while"];
    const LABEL_MARK: Lexeme<'static> = Lexeme::Symbol('\'');
    const LABEL_END: Lexeme<'static> = Lexeme::Symbol(':');

    pub fn new(lexemes: &'l [Lexeme<'t>], position: usize) -> Self {
        Self { lexemes, position }
    }

    pub fn before(self) -> &'l [Lexeme<'t>] {
        &self.lexemes[..self.position]
    }

    pub fn is_before(self, lexeme: Lexeme<'_>) -> bool {
        self.after().first() == Some(&lexeme)
    }

    pub fn is_at_an_operand(self) -> bool {
        match self.before().last() {
            Some(Lexeme::Symbol(symbol)) => Self::OPERAND_STARTS.contains(*symbol),
            Some(Lexeme::Word(word)) => Self::WORDS_BEFORE_AN_OPERAND.contains(word),
            Some(_) => false,
            None => true,
        }
    }

    pub fn own_label(self) -> Option<&'t str> {
        match self.before() {
            [.., Self::LABEL_MARK, Lexeme::Word(label), Self::LABEL_END] => Some(label),
            _ => None,
        }
    }

    pub fn target_label(self) -> Option<&'t str> {
        match self.after() {
            [Self::LABEL_MARK, Lexeme::Word(label), ..] => Some(label),
            _ => None,
        }
    }

    fn after(self) -> &'l [Lexeme<'t>] {
        self.lexemes.get(self.position + 1..).unwrap_or_default()
    }
}
