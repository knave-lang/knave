use super::lexeme::Lexeme;
use super::lexeme_generics::LexemeGenerics;
use super::template_symbols::TemplateSymbols;

#[derive(Clone, Copy)]
pub(super) struct OperatorPositions<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    generics: LexemeGenerics<'l, 't>,
}

impl<'l, 't> OperatorPositions<'l, 't> {
    const OPERATORS: &'static str = "+-*/%!<>=&|^";
    const COMPOUND_ASSIGNMENTS: &'static str = "+-*/%^&|";
    const SHIFTS: &'static str = "<>";
    const BEFORE_A_COMPARING_EQUALS: &'static str = "=!<>+-*/%^&|";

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

    pub fn assigns(&self, position: usize) -> bool {
        let equals = Some(TemplateSymbols::ASSIGNMENT);
        match self.symbol_at(position) {
            Some(TemplateSymbols::ASSIGNMENT) => self.assigns_plainly(position),
            Some(symbol) if Self::COMPOUND_ASSIGNMENTS.contains(symbol) => {
                self.symbol_at(position + 1) == equals
            }
            Some(symbol) if Self::SHIFTS.contains(symbol) => {
                self.symbol_at(position + 1) == Some(symbol)
                    && self.symbol_at(position + 2) == equals
            }
            _ => false,
        }
    }

    fn assigns_plainly(&self, position: usize) -> bool {
        let follows_an_operator = position
            .checked_sub(1)
            .and_then(|before| self.symbol_at(before))
            .is_some_and(|symbol| Self::BEFORE_A_COMPARING_EQUALS.contains(symbol));
        let continues = matches!(
            self.symbol_at(position + 1),
            Some(TemplateSymbols::ASSIGNMENT | TemplateSymbols::GENERICS_END)
        );
        !follows_an_operator && !continues
    }

    fn symbol_at(&self, position: usize) -> Option<char> {
        match self.lexemes.get(position) {
            Some(Lexeme::Symbol(symbol)) => Some(*symbol),
            _ => None,
        }
    }

    fn is_macro_bang(&self, position: usize) -> bool {
        let after_a_word = position
            .checked_sub(1)
            .is_some_and(|before| matches!(self.lexemes[before], Lexeme::Word(_)));
        self.lexemes[position] == Lexeme::Symbol(TemplateSymbols::MACRO)
            && after_a_word
            && self.lexemes.get(position + 1) != Some(&Lexeme::Symbol(TemplateSymbols::ASSIGNMENT))
    }
}
