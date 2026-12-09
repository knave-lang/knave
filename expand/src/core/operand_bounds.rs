use super::lexeme::Lexeme;
use super::lexeme_brackets::LexemeBrackets;
use super::lexeme_generics::LexemeGenerics;
use super::template_callee::{Callee, TemplateCallee};
use super::template_symbols::TemplateSymbols;

pub(super) struct OperandBounds<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    brackets: LexemeBrackets<'l, 't>,
    generics: LexemeGenerics<'l, 't>,
    callee: TemplateCallee<'l, 't>,
}

impl<'l, 't> OperandBounds<'l, 't> {
    const PREFIXES: &'static str = "-!*&";

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            brackets: LexemeBrackets::new(lexemes),
            generics: LexemeGenerics::new(lexemes),
            callee: TemplateCallee::new(lexemes),
        }
    }

    pub fn start(&self, end: usize) -> Option<usize> {
        if self.casts_at(end) {
            return self.start(end - 2);
        }
        let atom = self.atom_start(end)?;
        Some(self.prefixed_start(atom))
    }

    pub fn end(&self, start: usize) -> Option<usize> {
        let atom = (start..self.lexemes.len()).find(|&at| !Self::prefixes(self.lexemes[at]))?;
        let mut end = self.starts_a_value(atom).then(|| self.chain_end(atom))?;
        while self.casts_at(end + 2) {
            end += 2;
        }
        Some(end)
    }

    pub fn chain_end(&self, start: usize) -> usize {
        let mut end = self.group_end(start);
        while let Some(next) = self.postfix_end(end) {
            end = next;
        }
        end
    }

    pub fn chain_start(&self, end: usize) -> Option<usize> {
        (0..=end).find(|&start| self.starts_a_value(start) && self.chain_end(start) == end)
    }

    fn starts_a_value(&self, position: usize) -> bool {
        let lexeme = &self.lexemes[position];
        !matches!(lexeme, Lexeme::Symbol(_)) || LexemeBrackets::opens(lexeme)
    }

    fn group_end(&self, position: usize) -> usize {
        if LexemeBrackets::opens(&self.lexemes[position]) {
            self.brackets.matching_close(position)
        } else {
            position
        }
    }

    fn postfix_end(&self, end: usize) -> Option<usize> {
        let after = end + 1;
        match self.lexemes.get(after..)? {
            [
                Lexeme::Symbol(TemplateSymbols::PATH_SEPARATOR),
                Lexeme::Symbol(TemplateSymbols::PATH_SEPARATOR),
                ..,
            ] => self.path_segment_end(after + 2),
            [Lexeme::Symbol(TemplateSymbols::MEMBER), _, ..] => Some(after + 1),
            [Lexeme::Symbol(TemplateSymbols::MACRO), open, ..] if LexemeBrackets::opens(open) => {
                Some(self.brackets.matching_close(after + 1))
            }
            [Lexeme::Symbol(TemplateSymbols::TRY), ..] => Some(after),
            [open, ..] if LexemeBrackets::opens(open) => Some(self.brackets.matching_close(after)),
            _ => None,
        }
    }

    fn path_segment_end(&self, start: usize) -> Option<usize> {
        match self.lexemes.get(start) {
            Some(Lexeme::Word(_)) => Some(start),
            _ => self.generics.end(start),
        }
    }

    fn atom_start(&self, end: usize) -> Option<usize> {
        let start = match self.lexemes[end] {
            close if LexemeBrackets::closes(&close) => self.group_start(end)?,
            Lexeme::Symbol(_) => return None,
            _ => end,
        };
        match start.checked_sub(1).map(|before| self.lexemes[before]) {
            Some(Lexeme::Symbol(TemplateSymbols::MEMBER | TemplateSymbols::PATH_SEPARATOR)) => None,
            _ => Some(start),
        }
    }

    fn group_start(&self, close: usize) -> Option<usize> {
        let open = self.brackets.matching_open(close)?;
        let follows_a_callee = match self.lexemes[open] {
            Lexeme::Symbol(TemplateSymbols::GROUP) => self.callee.of_group(open) != Callee::Group,
            Lexeme::Symbol(TemplateSymbols::INDEX) => self.follows_a_value(open),
            _ => false,
        };
        (!follows_a_callee).then_some(open)
    }

    fn prefixed_start(&self, start: usize) -> usize {
        let mut start = start;
        while start
            .checked_sub(1)
            .is_some_and(|prefix| self.is_unary_prefix(prefix))
        {
            start -= 1;
        }
        start
    }

    fn is_unary_prefix(&self, position: usize) -> bool {
        Self::prefixes(self.lexemes[position]) && !self.follows_a_value(position)
    }

    fn prefixes(lexeme: Lexeme) -> bool {
        matches!(lexeme, Lexeme::Symbol(symbol) if Self::PREFIXES.contains(symbol))
    }

    fn follows_a_value(&self, position: usize) -> bool {
        position
            .checked_sub(1)
            .is_some_and(|before| TemplateSymbols::ends_a_value(&self.lexemes[before]))
    }

    fn casts_at(&self, target: usize) -> bool {
        target.checked_sub(1).is_some_and(|cast| {
            self.lexemes.get(cast) == Some(&Lexeme::Word(TemplateSymbols::CAST))
        }) && matches!(self.lexemes.get(target), Some(Lexeme::Word(_)))
    }
}
