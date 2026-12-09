use super::PrimitiveType;
use super::lexeme::Lexeme;
use super::lexeme_brackets::LexemeBrackets;
use super::lexeme_generics::LexemeGenerics;
use super::operator_operand::OperatorOperand;
use super::operator_positions::OperatorPositions;

pub(super) struct OperandValues<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    brackets: LexemeBrackets<'l, 't>,
    generics: LexemeGenerics<'l, 't>,
    operators: OperatorPositions<'l, 't>,
}

impl<'l, 't> OperandValues<'l, 't> {
    const MACRO: char = '!';
    const MEMBER: char = '.';
    const PATH_SEPARATOR: char = ':';
    const SEPARATOR: char = ',';
    const GROUP_END: char = ')';
    const CAST: &'static str = "as";
    const BOOLEANS: [&'static str; 2] = ["true", "false"];
    const BUILTIN_VALUE_MACROS: [&'static str; 3] = ["cfg", "column", "line"];
    const BUILTIN_VALUE_FUNCTIONS: [&'static str; 4] =
        ["align_of", "max_value", "min_value", "size_of"];

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            brackets: LexemeBrackets::new(lexemes),
            generics: LexemeGenerics::new(lexemes),
            operators: OperatorPositions::new(lexemes),
        }
    }

    pub fn beside(&self, operator: usize) -> [Option<OperatorOperand>; 2] {
        [self.left_of(operator), self.right_of(operator)]
    }

    fn left_of(&self, operator: usize) -> Option<OperatorOperand> {
        self.value_ending_at(operator.checked_sub(1)?)
    }

    fn right_of(&self, operator: usize) -> Option<OperatorOperand> {
        let start = operator + 1;
        let starts_a_value = self.lexemes.get(start).is_some_and(|lexeme| {
            !matches!(lexeme, Lexeme::Symbol(_)) || LexemeBrackets::opens(lexeme)
        });
        starts_a_value
            .then(|| self.chain_end(start))
            .and_then(|end| self.value_ending_at(end))
    }

    fn chain_end(&self, start: usize) -> usize {
        let mut end = self.group_end(start);
        while let Some(next) = self.postfix_end(end) {
            end = next;
        }
        end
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
                Lexeme::Symbol(Self::PATH_SEPARATOR),
                Lexeme::Symbol(Self::PATH_SEPARATOR),
                Lexeme::Word(_),
                ..,
            ] => Some(after + 2),
            [
                Lexeme::Symbol(Self::PATH_SEPARATOR),
                Lexeme::Symbol(Self::PATH_SEPARATOR),
                ..,
            ] => self.generics.end(after + 2),
            [Lexeme::Symbol(Self::MEMBER), _, ..] => Some(after + 1),
            [Lexeme::Symbol(Self::MACRO), open, ..] if LexemeBrackets::opens(open) => {
                Some(self.brackets.matching_close(after + 1))
            }
            [open, ..] if LexemeBrackets::opens(open) => Some(self.brackets.matching_close(after)),
            _ => None,
        }
    }

    fn value_ending_at(&self, end: usize) -> Option<OperatorOperand> {
        match self.lexemes.get(end)? {
            Lexeme::Symbol(symbol) => self.symbol_value(end, *symbol),
            Lexeme::Word(word) => Some(self.word_value(end, word)),
            literal => Some(self.literal_value(end, literal)),
        }
    }

    fn literal_value(&self, end: usize, literal: &Lexeme) -> OperatorOperand {
        let after_member = self.is_symbol_at(end.checked_sub(1), Self::MEMBER);
        match literal {
            Lexeme::Argument(_) | Lexeme::Number(_) if after_member => OperatorOperand::Other,
            Lexeme::Argument(index) => OperatorOperand::Argument(*index),
            Lexeme::Number(_) | Lexeme::Character => OperatorOperand::Builtin,
            _ => OperatorOperand::Other,
        }
    }

    fn symbol_value(&self, end: usize, symbol: char) -> Option<OperatorOperand> {
        if symbol == Self::GROUP_END {
            return Some(self.group_value(end));
        }
        let closes = LexemeBrackets::closes(&Lexeme::Symbol(symbol)) || self.generics.closes(end);
        closes.then_some(OperatorOperand::Other)
    }

    fn word_value(&self, end: usize, word: &str) -> OperatorOperand {
        let before = end.checked_sub(1);
        if self.is_symbol_at(before, Self::MEMBER) {
            OperatorOperand::Other
        } else if self.is_symbol_at(before, Self::PATH_SEPARATOR) {
            self.path_head(end)
                .map_or(OperatorOperand::Other, Self::primitive_value)
        } else if before.is_some_and(|at| self.lexemes[at] == Lexeme::Word(Self::CAST)) {
            Self::primitive_value(word)
        } else if Self::BOOLEANS.contains(&word) {
            OperatorOperand::Builtin
        } else {
            OperatorOperand::Other
        }
    }

    fn path_head(&self, end: usize) -> Option<&'t str> {
        let mut head = end;
        while self.is_symbol_at(head.checked_sub(1), Self::PATH_SEPARATOR)
            && self.is_symbol_at(head.checked_sub(2), Self::PATH_SEPARATOR)
            && self.is_word_at(head.checked_sub(3))
        {
            head -= 3;
        }
        match self.lexemes[head] {
            Lexeme::Word(word) => Some(word),
            _ => None,
        }
    }

    fn group_value(&self, close: usize) -> OperatorOperand {
        let Some(open) = self.brackets.matching_open(close) else {
            return OperatorOperand::Other;
        };
        let callee = open.checked_sub(1);
        if self.is_symbol_at(callee, Self::MACRO) {
            return self.macro_value(callee.and_then(|bang| bang.checked_sub(1)));
        }
        match callee.map(|at| self.lexemes[at]) {
            Some(Lexeme::Word(Self::CAST)) => OperatorOperand::Other,
            Some(Lexeme::Word(name)) => Self::call_value(name),
            Some(Lexeme::Symbol(_)) if self.generics.closes(open - 1) => {
                self.turbofish_call_value(open - 1)
            }
            Some(Lexeme::Argument(_)) => OperatorOperand::Other,
            Some(closing) if LexemeBrackets::closes(&closing) => OperatorOperand::Other,
            _ => self.contents_value(open, close),
        }
    }

    fn macro_value(&self, name_position: Option<usize>) -> OperatorOperand {
        match name_position.map(|at| self.lexemes[at]) {
            Some(Lexeme::Word(name)) if Self::BUILTIN_VALUE_MACROS.contains(&name) => {
                OperatorOperand::Builtin
            }
            _ => OperatorOperand::Other,
        }
    }

    fn turbofish_call_value(&self, generics_end: usize) -> OperatorOperand {
        let name = self
            .generics
            .start(generics_end)
            .and_then(|start| start.checked_sub(3))
            .map(|at| self.lexemes[at]);
        match name {
            Some(Lexeme::Word(name)) => Self::call_value(name),
            _ => OperatorOperand::Other,
        }
    }

    fn call_value(name: &str) -> OperatorOperand {
        if Self::BUILTIN_VALUE_FUNCTIONS.contains(&name) {
            OperatorOperand::Builtin
        } else {
            OperatorOperand::Other
        }
    }

    fn contents_value(&self, open: usize, close: usize) -> OperatorOperand {
        let top_level = self.brackets.top_level_inside(open, close);
        let is_tuple = top_level
            .iter()
            .any(|&at| self.lexemes[at] == Lexeme::Symbol(Self::SEPARATOR));
        if is_tuple || open + 1 == close {
            OperatorOperand::Other
        } else if top_level.iter().any(|&at| self.operators.is_operator(at)) {
            OperatorOperand::Builtin
        } else {
            self.value_ending_at(close - 1)
                .unwrap_or(OperatorOperand::Other)
        }
    }

    fn is_symbol_at(&self, position: Option<usize>, symbol: char) -> bool {
        position.is_some_and(|at| self.lexemes[at] == Lexeme::Symbol(symbol))
    }

    fn is_word_at(&self, position: Option<usize>) -> bool {
        position.is_some_and(|at| matches!(self.lexemes[at], Lexeme::Word(_)))
    }

    fn primitive_value(name: &str) -> OperatorOperand {
        if PrimitiveType::all().any(|primitive| primitive.names().rust() == name) {
            OperatorOperand::Builtin
        } else {
            OperatorOperand::Other
        }
    }
}
