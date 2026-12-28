use super::expression_operators::{BinaryOperator, OperatorToken};
use super::lexeme::Lexeme;
use super::template_paths::TemplatePaths;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OperandNeighbor {
    ArgumentEdge,
    Operator(OperatorToken),
    Reference,
}

impl OperandNeighbor {
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const DEREFERENCE: Lexeme<'static> = Lexeme::Symbol('*');
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const ASSIGNMENT: Lexeme<'static> = Lexeme::Symbol('=');
    const SEPARATOR: Lexeme<'static> = Lexeme::Symbol(',');
    const CLOSURE_PARAMETERS: char = '|';
    const ARGUMENT_STARTS: &'static str = "([{,";
    const ARGUMENT_ENDS: &'static str = ")]},";
    const VALUE_ENDS: &'static str = ")]}?";

    pub fn before(lexemes: &[Lexeme]) -> Option<Self> {
        if Self::starts_an_argument(lexemes) {
            Some(Self::ArgumentEdge)
        } else if Self::ends_in_a_reference(lexemes) {
            Some(Self::Reference)
        } else {
            Self::operator_before(lexemes)
        }
    }

    pub fn after(lexemes: &[Lexeme]) -> Option<Self> {
        if Self::is_one_of(lexemes.first(), Self::ARGUMENT_ENDS) {
            return Some(Self::ArgumentEdge);
        }
        match OperatorToken::read(lexemes)? {
            (OperatorToken::Binary(BinaryOperator::And | BinaryOperator::ShiftLeft), _) => None,
            (operator, _) => Some(Self::Operator(operator)),
        }
    }

    pub fn tighter(self, right: Self) -> Self {
        if right.is_assignment() || right.strength() > self.strength() {
            right
        } else {
            self
        }
    }

    fn is_assignment(self) -> bool {
        matches!(self, Self::Operator(OperatorToken::Assignment(_)))
    }

    fn strength(self) -> Option<u8> {
        match self {
            Self::ArgumentEdge => None,
            Self::Operator(operator) => Some(operator.precedence()),
            Self::Reference => Some(u8::MAX),
        }
    }

    fn starts_an_argument(before: &[Lexeme]) -> bool {
        Self::is_one_of(before.last(), Self::ARGUMENT_STARTS) || Self::names_an_argument(before)
    }

    fn names_an_argument(before: &[Lexeme]) -> bool {
        matches!(before, [name @ .., Self::ASSIGNMENT]
            if Self::may_name_an_argument(name) && Self::holds_a_format_text(name))
    }

    fn holds_a_format_text(before: &[Lexeme]) -> bool {
        (before.windows(2)).any(|pair| *pair == [Lexeme::Text, Self::SEPARATOR])
    }

    fn ends_in_a_reference(before: &[Lexeme]) -> bool {
        let owner = Self::before_the_references(before);
        owner.len() < before.len()
            && !Self::ends_in_a_dereference(owner)
            && matches!(owner.last(), Some(Lexeme::Symbol(symbol))
                if *symbol != Self::CLOSURE_PARAMETERS && !Self::VALUE_ENDS.contains(*symbol))
    }

    fn ends_in_a_dereference(before: &[Lexeme]) -> bool {
        matches!(before, [left @ .., Self::DEREFERENCE] if !Self::ends_a_value(left))
    }

    fn before_the_references<'l, 't>(before: &'l [Lexeme<'t>]) -> &'l [Lexeme<'t>] {
        match before {
            [rest @ .., Self::REFERENCE] | [rest @ .., Self::REFERENCE, Self::MUTABLE] => {
                Self::before_the_references(rest)
            }
            _ => before,
        }
    }

    fn operator_before(before: &[Lexeme]) -> Option<Self> {
        let (left, operator) = OperatorToken::read_at_the_end(before)?;
        Self::reads_one_way(operator, left).then_some(Self::Operator(operator))
    }

    fn reads_one_way(operator: OperatorToken, left: &[Lexeme]) -> bool {
        match operator {
            OperatorToken::Binary(
                BinaryOperator::And | BinaryOperator::Or | BinaryOperator::BitOr,
            ) => false,
            OperatorToken::Binary(
                BinaryOperator::BitAnd | BinaryOperator::Subtract | BinaryOperator::Multiply,
            ) => Self::ends_a_value(left),
            OperatorToken::Assignment(None) => !Self::may_name_an_argument(left),
            _ => true,
        }
    }

    fn may_name_an_argument(left: &[Lexeme]) -> bool {
        matches!(left, [.., Self::SEPARATOR, Lexeme::Word(_)])
    }

    fn ends_a_value(lexemes: &[Lexeme]) -> bool {
        lexemes.last().is_some_and(|lexeme| match lexeme {
            Lexeme::Word(word) => !TemplatePaths::is_keyword(word),
            Lexeme::Symbol(symbol) => Self::VALUE_ENDS.contains(*symbol),
            _ => true,
        })
    }

    fn is_one_of(lexeme: Option<&Lexeme>, symbols: &str) -> bool {
        matches!(lexeme, Some(Lexeme::Symbol(symbol)) if symbols.contains(*symbol))
    }
}
