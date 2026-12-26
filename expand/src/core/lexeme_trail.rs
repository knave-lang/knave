use super::lexeme::Lexeme;

#[derive(Default)]
pub(super) struct LexemeTrail<'t> {
    previous: Option<Lexeme<'t>>,
    names_a_cast_type: bool,
}

impl<'t> LexemeTrail<'t> {
    const CAST: Lexeme<'static> = Lexeme::Word("as");
    const POINTER_MARKS: &'static str = "*&";
    const NAME_MARKS: &'static str = ":'";
    const WORDS_BEFORE_A_POINTER: [&'static str; 3] = ["as", "const", "mut"];

    pub fn follow(&mut self, lexeme: Lexeme<'t>) {
        self.names_a_cast_type =
            lexeme == Self::CAST || (self.names_a_cast_type && self.continues_a_type(lexeme));
        self.previous = Some(lexeme);
    }

    fn continues_a_type(&self, lexeme: Lexeme<'t>) -> bool {
        match lexeme {
            Lexeme::Word(_) | Lexeme::Name => true,
            Lexeme::Symbol(symbol) => {
                Self::NAME_MARKS.contains(symbol)
                    || (Self::POINTER_MARKS.contains(symbol) && self.expects_a_pointer())
            }
            _ => false,
        }
    }

    fn expects_a_pointer(&self) -> bool {
        match self.previous {
            Some(Lexeme::Word(word)) => Self::WORDS_BEFORE_A_POINTER.contains(&word),
            Some(Lexeme::Symbol(symbol)) => Self::POINTER_MARKS.contains(symbol),
            _ => false,
        }
    }

    pub fn names_a_cast_type(&self) -> bool {
        self.names_a_cast_type
    }

    pub fn follows(&self, lexeme: Lexeme<'t>) -> bool {
        self.previous == Some(lexeme)
    }

    pub fn ends_operand(&self) -> bool {
        self.previous.is_some_and(Lexeme::ends_operand)
    }
}
