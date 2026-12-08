use super::lexeme::Lexeme;
use super::lexeme_generics::LexemeGenerics;

#[derive(Clone, Copy)]
pub(super) struct OperatorPositions<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    generics: LexemeGenerics<'l, 't>,
}

impl<'l, 't> OperatorPositions<'l, 't> {
    pub const OPERATORS: &'static str = "+-*/%!<>=&|^";
    const MACRO: char = '!';
    const ASSIGNMENT: char = '=';

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            generics: LexemeGenerics::new(lexemes),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.lexemes.len()).filter(|&position| self.is_operator(position))
    }

    pub fn is_operator(&self, position: usize) -> bool {
        matches!(self.lexemes[position], Lexeme::Symbol(symbol) if Self::OPERATORS.contains(symbol))
            && !self.is_macro_bang(position)
            && !self.generics.opens(position)
            && !self.generics.closes(position)
    }

    fn is_macro_bang(&self, position: usize) -> bool {
        let after_a_word = position
            .checked_sub(1)
            .is_some_and(|before| matches!(self.lexemes[before], Lexeme::Word(_)));
        self.lexemes[position] == Lexeme::Symbol(Self::MACRO)
            && after_a_word
            && self.lexemes.get(position + 1) != Some(&Lexeme::Symbol(Self::ASSIGNMENT))
    }
}
