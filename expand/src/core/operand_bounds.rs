use super::lexeme::Lexeme;
use super::lexeme_brackets::LexemeBrackets;

pub(super) struct OperandBounds<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    brackets: LexemeBrackets<'l, 't>,
}

impl<'l, 't> OperandBounds<'l, 't> {
    const PREFIXES: &'static str = "-!*&";
    const POSTFIXES: &'static str = ".([?:!";
    const VALUE_END_SYMBOLS: &'static str = ")]?";
    const CALLEE_ENDS: &'static str = ")]>!";
    const PATH_OR_MEMBER: &'static str = ".:";
    const GROUP: char = '(';
    const INDEX: char = '[';
    const CAST: &'static str = "as";

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            brackets: LexemeBrackets::new(lexemes),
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
        let mut end = self.atom_end(atom)?;
        if self.continues_past(end) {
            return None;
        }
        while self.casts_at(end + 2) {
            end += 2;
        }
        Some(end)
    }

    fn atom_start(&self, end: usize) -> Option<usize> {
        let start = match self.lexemes[end] {
            Lexeme::Symbol(close) if LexemeBrackets::closes(&Lexeme::Symbol(close)) => {
                self.group_start(end)?
            }
            Lexeme::Symbol(_) => return None,
            _ => end,
        };
        match self.before(start) {
            Some(Lexeme::Symbol(symbol)) if Self::PATH_OR_MEMBER.contains(symbol) => None,
            _ => Some(start),
        }
    }

    fn group_start(&self, close: usize) -> Option<usize> {
        let open = self.brackets.matching_open(close)?;
        let follows_a_callee = match (self.lexemes[open], self.before(open)) {
            (Lexeme::Symbol(Self::GROUP), Some(Lexeme::Symbol(symbol))) => {
                Self::CALLEE_ENDS.contains(symbol)
            }
            (Lexeme::Symbol(Self::GROUP), Some(_)) => true,
            (Lexeme::Symbol(Self::INDEX), _) => self.ends_a_value(open.checked_sub(1)),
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
        Self::prefixes(self.lexemes[position]) && !self.ends_a_value(position.checked_sub(1))
    }

    fn prefixes(lexeme: Lexeme) -> bool {
        matches!(lexeme, Lexeme::Symbol(symbol) if Self::PREFIXES.contains(symbol))
    }

    fn ends_a_value(&self, position: Option<usize>) -> bool {
        match position.map(|at| self.lexemes[at]) {
            Some(Lexeme::Symbol(symbol)) => Self::VALUE_END_SYMBOLS.contains(symbol),
            Some(Lexeme::Word(word)) => word != Self::CAST,
            Some(_) => true,
            None => false,
        }
    }

    fn atom_end(&self, start: usize) -> Option<usize> {
        match self.lexemes[start] {
            open if LexemeBrackets::opens(&open) => Some(self.brackets.matching_close(start)),
            Lexeme::Symbol(_) => None,
            _ => Some(start),
        }
    }

    fn continues_past(&self, end: usize) -> bool {
        matches!(self.lexemes.get(end + 1),
            Some(Lexeme::Symbol(symbol)) if Self::POSTFIXES.contains(*symbol))
    }

    fn casts_at(&self, target: usize) -> bool {
        target
            .checked_sub(1)
            .is_some_and(|cast| self.lexemes.get(cast) == Some(&Lexeme::Word(Self::CAST)))
            && matches!(self.lexemes.get(target), Some(Lexeme::Word(_)))
    }

    fn before(&self, position: usize) -> Option<Lexeme<'t>> {
        position.checked_sub(1).map(|at| self.lexemes[at])
    }
}
