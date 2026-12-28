use super::lexeme::Lexeme;
use super::operand_neighbor::OperandNeighbor;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum OperandForm {
    Referenced,
    Whole,
    Unclear,
    Combined,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroOperands {
    written: Vec<(usize, OperandForm)>,
}

impl MacroOperands {
    pub(super) fn in_group(group: &[Lexeme]) -> Self {
        let mut found = Self::default();
        let mut depth = 0_usize;
        for (position, lexeme) in group.iter().enumerate() {
            match lexeme {
                Lexeme::Symbol('(' | '[' | '{') => depth += 1,
                Lexeme::Symbol(')' | ']' | '}') => depth = depth.saturating_sub(1),
                Lexeme::Argument(index) => {
                    let form = Self::form_at(depth, &group[..position], &group[position + 1..]);
                    found.written.push((*index, form));
                }
                _ => {}
            }
        }
        found
    }

    pub(super) fn form_of(&self, argument: usize) -> Option<OperandForm> {
        (self.written.iter())
            .filter(|(index, _)| *index == argument)
            .map(|(_, form)| *form)
            .max()
    }

    fn form_at(depth: usize, before: &[Lexeme], after: &[Lexeme]) -> OperandForm {
        match (
            OperandNeighbor::before(before),
            OperandNeighbor::after(after),
        ) {
            (Some(left), Some(right)) if depth == 1 => Self::form_beside(left.tighter(right)),
            _ => OperandForm::Unclear,
        }
    }

    fn form_beside(neighbor: OperandNeighbor) -> OperandForm {
        match neighbor {
            OperandNeighbor::ArgumentEdge => OperandForm::Whole,
            OperandNeighbor::Reference => OperandForm::Referenced,
            OperandNeighbor::Operator(operator) if operator.compares() => OperandForm::Referenced,
            OperandNeighbor::Operator(_) => OperandForm::Combined,
        }
    }
}
