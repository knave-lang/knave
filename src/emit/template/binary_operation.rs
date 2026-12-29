use crate::core::Piece;
use crate::emit::fragment::Code;
use crate::emit::operator::{RustOperator, RustText, Side};

pub(super) struct BinaryOperation {
    operator: RustOperator,
    position: usize,
}

impl BinaryOperation {
    pub(super) fn of(pieces: &[Piece]) -> Option<Self> {
        let mut found = None;
        for (position, piece) in pieces.iter().enumerate() {
            let Piece::Literal(literal) = piece else {
                continue;
            };
            for token in RustText::new(literal).tokens() {
                let Some(operator) = RustOperator::at(token) else {
                    continue;
                };
                if !Self::has_operands(pieces, position) {
                    continue;
                }
                if found.is_some() {
                    return None;
                }
                found = Some(Self { operator, position });
            }
        }
        found
    }

    fn has_operands(pieces: &[Piece], position: usize) -> bool {
        pieces[..position].iter().any(Self::is_operand)
            && pieces[position + 1..].iter().any(Self::is_operand)
    }

    fn is_operand(piece: &Piece) -> bool {
        match piece {
            Piece::Placeholder { .. }
            | Piece::TypePlaceholder { .. }
            | Piece::TypeNamePlaceholder { .. }
            | Piece::BinderPlaceholder { .. }
            | Piece::FormatPlaceholder { .. } => true,
            Piece::Literal(literal) => !literal.trim().is_empty(),
        }
    }

    pub(super) fn keeps_operator_of(&self, operand: &Code, position: usize) -> bool {
        RustOperator::outermost(&operand.text())
            .is_some_and(|inner| !inner.needs_parentheses(self.operator, self.side_of(position)))
    }

    fn side_of(&self, position: usize) -> Side {
        if position < self.position {
            Side::Left
        } else {
            Side::Right
        }
    }
}
