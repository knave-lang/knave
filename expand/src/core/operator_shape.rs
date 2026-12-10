use super::arithmetic::{Arithmetic, ArithmeticOperator};
use super::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorShape {
    LogicalNot,
    Negation,
    Arithmetic(Arithmetic),
}

impl OperatorShape {
    pub const NEGATION: char = '-';
    const LOGICAL_NOT: char = '!';

    pub(super) fn of(lexemes: &[Lexeme]) -> Option<Self> {
        match lexemes {
            [Lexeme::Symbol(Self::LOGICAL_NOT), Lexeme::Argument(_)] => Some(Self::LogicalNot),
            [Lexeme::Symbol(Self::NEGATION), Lexeme::Argument(_)] => Some(Self::Negation),
            [
                Lexeme::Argument(left),
                Lexeme::Symbol(symbol),
                Lexeme::Argument(right),
            ] => ArithmeticOperator::of(*symbol).map(|operator| {
                Self::Arithmetic(Arithmetic {
                    operator,
                    left: *left,
                    right: *right,
                })
            }),
            _ => None,
        }
    }
}
