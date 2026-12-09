use super::lexeme::Lexeme;
use super::template_symbols::TemplateSymbols;

#[derive(Clone, Copy)]
pub(super) struct LexemeGenerics<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
}

impl<'l, 't> LexemeGenerics<'l, 't> {
    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self { lexemes }
    }

    pub fn start(&self, end: usize) -> Option<usize> {
        let mut depth = 0;
        (0..=end).rev().find(|&position| {
            depth += self.depth_change(position);
            depth == 0
        })
    }

    pub fn end(&self, start: usize) -> Option<usize> {
        let mut depth = 0;
        (start..self.lexemes.len()).find(|&position| {
            depth -= self.depth_change(position);
            depth == 0
        })
    }

    pub fn closes(&self, position: usize) -> bool {
        self.lexemes[position] == Lexeme::Symbol(TemplateSymbols::GENERICS_END)
            && self.start(position).is_some_and(|start| self.opens(start))
    }

    pub fn opens(&self, position: usize) -> bool {
        self.lexemes[position] == Lexeme::Symbol(TemplateSymbols::GENERICS_START)
            && position.checked_sub(1).map(|before| &self.lexemes[before])
                == Some(&Lexeme::Symbol(TemplateSymbols::PATH_SEPARATOR))
    }

    fn depth_change(&self, position: usize) -> i32 {
        match self.lexemes[position] {
            Lexeme::Symbol(TemplateSymbols::GENERICS_END) => 1,
            Lexeme::Symbol(TemplateSymbols::GENERICS_START) => -1,
            _ => 0,
        }
    }
}
