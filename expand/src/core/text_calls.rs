use super::lexeme::Lexeme;

pub(super) struct TextCalls<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
}

impl<'l, 't> TextCalls<'l, 't> {
    const CAST: &'static str = "as";
    const CALL: char = '(';
    const MACRO: char = '!';
    const ASSIGNMENT: char = '=';
    const GENERICS_START: char = '<';
    const GENERICS_END: char = '>';
    const PATH_SEPARATOR: char = ':';
    const PROMOTABLE_FUNCTIONS: [&'static str; 6] = [
        "align_of",
        "max_value",
        "min_value",
        "null",
        "null_mut",
        "size_of",
    ];
    const LITERAL_MACROS: [&'static str; 9] = [
        "cfg",
        "column",
        "concat",
        "env",
        "file",
        "line",
        "module_path",
        "option_env",
        "stringify",
    ];

    pub(super) fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self { lexemes }
    }

    pub(super) fn any(&self) -> bool {
        self.calls_function() || self.calls_macro()
    }

    pub(super) fn is_literal_macro(name: &str) -> bool {
        Self::LITERAL_MACROS.contains(&name)
    }

    pub(super) fn calls_macro_at(&self, position: usize) -> bool {
        let after_a_word = position
            .checked_sub(1)
            .is_some_and(|before| matches!(self.lexemes[before], Lexeme::Word(_)));
        after_a_word && self.lexemes.get(position + 1) != Some(&Lexeme::Symbol(Self::ASSIGNMENT))
    }

    fn calls_function(&self) -> bool {
        self.positions_of(Self::CALL)
            .filter_map(|open| self.callee(open))
            .any(Self::names_function)
    }

    fn calls_macro(&self) -> bool {
        self.positions_of(Self::MACRO).any(|position| {
            self.calls_macro_at(position)
                && !matches!(self.lexemes[position - 1],
                    Lexeme::Word(name) if Self::is_literal_macro(name))
        })
    }

    fn positions_of(&self, symbol: char) -> impl Iterator<Item = usize> + '_ {
        (0..self.lexemes.len())
            .filter(move |&position| self.lexemes[position] == Lexeme::Symbol(symbol))
    }

    fn callee(&self, open: usize) -> Option<&'t str> {
        let before = open.checked_sub(1)?;
        match self.lexemes[before] {
            Lexeme::Word(name) if name != Self::CAST => Some(name),
            Lexeme::Symbol(Self::GENERICS_END) => self.turbofish_callee(before),
            _ => None,
        }
    }

    fn turbofish_callee(&self, end: usize) -> Option<&'t str> {
        let start = self.generics_start(end)?;
        match self.lexemes.get(start.checked_sub(3)?..start)? {
            [
                Lexeme::Word(name),
                Lexeme::Symbol(Self::PATH_SEPARATOR),
                Lexeme::Symbol(Self::PATH_SEPARATOR),
            ] => Some(name),
            _ => None,
        }
    }

    fn generics_start(&self, end: usize) -> Option<usize> {
        let mut depth = 0;
        (0..=end).rev().find(|&position| {
            depth += self.nesting(position);
            depth == 0
        })
    }

    fn nesting(&self, position: usize) -> i32 {
        match self.lexemes[position] {
            Lexeme::Symbol(Self::GENERICS_END) => 1,
            Lexeme::Symbol(Self::GENERICS_START) => -1,
            _ => 0,
        }
    }

    fn names_function(name: &str) -> bool {
        !name.starts_with(char::is_uppercase) && !Self::PROMOTABLE_FUNCTIONS.contains(&name)
    }
}
