use super::lexeme::Lexeme;

#[derive(Clone, Copy)]
pub(super) struct LexemeBrackets<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
}

impl<'l, 't> LexemeBrackets<'l, 't> {
    const OPENING: &'static str = "([{";
    const CLOSING: &'static str = ")]}";

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self { lexemes }
    }

    pub fn opens(lexeme: &Lexeme) -> bool {
        matches!(lexeme, Lexeme::Symbol(symbol) if Self::OPENING.contains(*symbol))
    }

    pub fn closes(lexeme: &Lexeme) -> bool {
        matches!(lexeme, Lexeme::Symbol(symbol) if Self::CLOSING.contains(*symbol))
    }

    pub fn matching_close(&self, open: usize) -> usize {
        let mut depth = 0;
        (open..self.lexemes.len())
            .find(|&position| {
                depth += Self::depth_change(&self.lexemes[position]);
                depth == 0
            })
            .unwrap_or(self.lexemes.len())
    }

    pub fn matching_open(&self, close: usize) -> Option<usize> {
        let mut depth = 0;
        (0..=close).rev().find(|&position| {
            depth -= Self::depth_change(&self.lexemes[position]);
            depth == 0
        })
    }

    pub fn top_level_inside(&self, open: usize, close: usize) -> Vec<usize> {
        let mut depth = 0;
        (open + 1..close)
            .filter(|&position| {
                let lexeme = &self.lexemes[position];
                let at_top = depth == 0 && !Self::opens(lexeme) && !Self::closes(lexeme);
                depth += Self::depth_change(lexeme);
                at_top
            })
            .collect()
    }

    fn depth_change(lexeme: &Lexeme) -> i32 {
        if Self::opens(lexeme) {
            1
        } else if Self::closes(lexeme) {
            -1
        } else {
            0
        }
    }
}
