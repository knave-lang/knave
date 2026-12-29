use super::lexeme::Lexeme;

#[derive(Default)]
pub(super) struct LexemeTrail<'t> {
    previous: Option<Lexeme<'t>>,
    before_previous: Option<Lexeme<'t>>,
    names_a_cast_type: bool,
}

impl<'t> LexemeTrail<'t> {
    const CAST: Lexeme<'static> = Lexeme::Word("as");
    const POINTER_MARKS: &'static str = "*&";
    const NAME_MARKS: &'static str = ":'";
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const PATTERN_MACROS: [&'static str; 3] = ["matches", "assert_matches", "debug_assert_matches"];
    const WORDS_BEFORE_AN_ASYNC_BLOCK: [&'static str; 2] = ["async", "move"];
    const LABEL_MARK: Lexeme<'static> = Lexeme::Symbol('\'');
    const JUMPS: [Lexeme<'static>; 2] = [Lexeme::Word("break"), Lexeme::Word("continue")];
    const LESS: Lexeme<'static> = Lexeme::Symbol('<');
    const WORDS_BEFORE_A_POINTER: [&'static str; 3] = ["as", "const", "mut"];

    pub fn follow(&mut self, lexeme: Lexeme<'t>) {
        self.names_a_cast_type =
            lexeme == Self::CAST || (self.names_a_cast_type && self.continues_a_type(lexeme));
        if self.is_labelling_a_jump() {
            self.previous = self.before_previous.take();
        } else {
            self.before_previous = self.previous.replace(lexeme);
        }
    }

    fn is_labelling_a_jump(&self) -> bool {
        self.follows(Self::LABEL_MARK) && Self::is_a_jump(self.before_previous)
    }

    fn is_a_jump(lexeme: Option<Lexeme<'t>>) -> bool {
        lexeme.is_some_and(|lexeme| Self::JUMPS.contains(&lexeme))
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

    pub fn follows(&self, lexeme: Lexeme<'t>) -> bool {
        self.previous == Some(lexeme)
    }

    pub fn calls_a_pattern_macro(&self) -> bool {
        self.follows(Self::MACRO_MARK)
            && matches!(self.before_previous, Some(Lexeme::Word(word)) if Self::PATTERN_MACROS.contains(&word))
    }

    pub fn starts_an_async_block(&self) -> bool {
        matches!(self.previous, Some(Lexeme::Word(word)) if Self::WORDS_BEFORE_AN_ASYNC_BLOCK.contains(&word))
    }

    pub fn ends_operand(&self) -> bool {
        self.previous.is_some_and(Lexeme::ends_operand)
    }
    pub fn ends_a_head(&self) -> bool {
        self.ends_operand() || Self::is_a_jump(self.previous)
    }

    pub fn expects_generics(&self) -> bool {
        self.names_a_cast_type || !(self.ends_operand() || self.follows(Self::LESS))
    }
}
