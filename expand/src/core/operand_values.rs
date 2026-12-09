use super::PrimitiveType;
use super::lexeme::Lexeme;
use super::lexeme_brackets::LexemeBrackets;
use super::lexeme_generics::LexemeGenerics;
use super::operand_bounds::OperandBounds;
use super::operator_operand::OperatorOperand;
use super::operator_positions::OperatorPositions;
use super::template_callee::TemplateCallee;
use super::template_symbols::TemplateSymbols;

pub(super) struct OperandValues<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    brackets: LexemeBrackets<'l, 't>,
    generics: LexemeGenerics<'l, 't>,
    bounds: OperandBounds<'l, 't>,
    callee: TemplateCallee<'l, 't>,
    operators: OperatorPositions<'l, 't>,
}

impl<'l, 't> OperandValues<'l, 't> {
    const BOOLEANS: [&'static str; 2] = ["true", "false"];

    pub fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            brackets: LexemeBrackets::new(lexemes),
            generics: LexemeGenerics::new(lexemes),
            bounds: OperandBounds::new(lexemes),
            callee: TemplateCallee::new(lexemes),
            operators: OperatorPositions::new(lexemes),
        }
    }

    pub fn beside(&self, operator: usize) -> [Option<OperatorOperand>; 2] {
        [self.left_of(operator), self.right_of(operator)]
    }

    fn left_of(&self, operator: usize) -> Option<OperatorOperand> {
        let end = operator.checked_sub(1)?;
        match self.bounds.chain_start(end) {
            Some(head) => self.chain_value(head, end),
            None => self.value_ending_at(end),
        }
    }

    fn right_of(&self, operator: usize) -> Option<OperatorOperand> {
        let start = operator + 1;
        let starts_a_value = self.lexemes.get(start).is_some_and(|lexeme| {
            !matches!(lexeme, Lexeme::Symbol(_)) || LexemeBrackets::opens(lexeme)
        });
        starts_a_value.then(|| self.chain_value(start, self.bounds.chain_end(start)))?
    }

    fn chain_value(&self, head: usize, end: usize) -> Option<OperatorOperand> {
        match self.lexemes[head] {
            Lexeme::Argument(index) if head < end => Some(OperatorOperand::Receiver(index)),
            _ => self.value_ending_at(end),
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
        let after_member = self.is_symbol_at(end.checked_sub(1), TemplateSymbols::MEMBER);
        match literal {
            Lexeme::Argument(_) | Lexeme::Number(_) if after_member => OperatorOperand::Other,
            Lexeme::Argument(index) => OperatorOperand::Argument(*index),
            Lexeme::Number(_) | Lexeme::Character => OperatorOperand::Builtin,
            _ => OperatorOperand::Other,
        }
    }

    fn symbol_value(&self, end: usize, symbol: char) -> Option<OperatorOperand> {
        if symbol == TemplateSymbols::GROUP_END {
            return Some(self.group_value(end));
        }
        let closes = LexemeBrackets::closes(&Lexeme::Symbol(symbol))
            || symbol == TemplateSymbols::TRY
            || self.generics.closes(end);
        closes.then_some(OperatorOperand::Other)
    }

    fn word_value(&self, end: usize, word: &str) -> OperatorOperand {
        let before = end.checked_sub(1);
        if self.is_symbol_at(before, TemplateSymbols::MEMBER) {
            OperatorOperand::Other
        } else if self.is_symbol_at(before, TemplateSymbols::PATH_SEPARATOR) {
            self.path_head(end)
                .map_or(OperatorOperand::Other, Self::primitive_value)
        } else if before.is_some_and(|at| self.lexemes[at] == Lexeme::Word(TemplateSymbols::CAST)) {
            Self::primitive_value(word)
        } else if Self::BOOLEANS.contains(&word) {
            OperatorOperand::Builtin
        } else {
            OperatorOperand::Other
        }
    }

    fn path_head(&self, end: usize) -> Option<&'t str> {
        let mut head = end;
        while self.is_symbol_at(head.checked_sub(1), TemplateSymbols::PATH_SEPARATOR)
            && self.is_symbol_at(head.checked_sub(2), TemplateSymbols::PATH_SEPARATOR)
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
        self.callee
            .of_group(open)
            .value()
            .unwrap_or_else(|| self.contents_value(open, close))
    }

    fn contents_value(&self, open: usize, close: usize) -> OperatorOperand {
        let top_level = self.brackets.top_level_inside(open, close);
        let is_tuple = top_level
            .iter()
            .any(|&at| self.lexemes[at] == Lexeme::Symbol(TemplateSymbols::SEPARATOR));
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
        match PrimitiveType::named_in_rust(name) {
            Some(_) => OperatorOperand::Builtin,
            None => OperatorOperand::Other,
        }
    }
}
