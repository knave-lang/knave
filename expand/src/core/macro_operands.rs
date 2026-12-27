use super::expression_operators::OperatorToken;
use super::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum OperandForm {
    Referenced,
    Whole,
    Nested,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroOperands {
    written: Vec<(usize, OperandForm)>,
}

impl MacroOperands {
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const MUTABLE: Lexeme<'static> = Lexeme::Word("mut");
    const ASSIGNMENT: Lexeme<'static> = Lexeme::Symbol('=');
    const CLOSURE_PARAMETERS: Lexeme<'static> = Lexeme::Symbol('|');
    const BIT_AND: usize = 1;
    const VALUE_ENDS: &'static str = ")]}?";
    const BEFORE_AN_OPERAND: [Lexeme<'static>; 5] = [
        Lexeme::Symbol('('),
        Lexeme::Symbol('['),
        Lexeme::Symbol('{'),
        Lexeme::Symbol(','),
        Self::ASSIGNMENT,
    ];
    const AFTER_AN_OPERAND: [Lexeme<'static>; 4] = [
        Lexeme::Symbol(')'),
        Lexeme::Symbol(']'),
        Lexeme::Symbol('}'),
        Lexeme::Symbol(','),
    ];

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
        let ends = (after.first()).is_some_and(|lexeme| Self::AFTER_AN_OPERAND.contains(lexeme));
        let unreferenced = Self::before_the_references(before);
        if depth != 1 || !ends {
            OperandForm::Nested
        } else if unreferenced.len() == before.len() {
            Self::form_without_a_reference(before)
        } else {
            Self::form_after_ampersands(unreferenced, before.len() - unreferenced.len())
        }
    }

    fn form_without_a_reference(before: &[Lexeme]) -> OperandForm {
        if Self::ends_in_a_comparison(before) {
            OperandForm::Referenced
        } else if Self::starts_an_operand(before) {
            OperandForm::Whole
        } else {
            OperandForm::Nested
        }
    }

    fn form_after_ampersands(before: &[Lexeme], ampersands: usize) -> OperandForm {
        match before.last() {
            Some(&Self::CLOSURE_PARAMETERS) => OperandForm::Nested,
            Some(left) if !Self::ends_a_value(left) => OperandForm::Referenced,
            _ if ampersands == Self::BIT_AND => OperandForm::Whole,
            _ => OperandForm::Nested,
        }
    }

    fn ends_a_value(lexeme: &Lexeme) -> bool {
        match lexeme {
            Lexeme::Symbol(symbol) => Self::VALUE_ENDS.contains(*symbol),
            _ => true,
        }
    }

    fn before_the_references<'l, 't>(before: &'l [Lexeme<'t>]) -> &'l [Lexeme<'t>] {
        match before {
            [rest @ .., Self::REFERENCE] | [rest @ .., Self::REFERENCE, Self::MUTABLE] => {
                Self::before_the_references(rest)
            }
            _ => before,
        }
    }

    fn starts_an_operand(before: &[Lexeme]) -> bool {
        (before.last()).is_some_and(|lexeme| Self::BEFORE_AN_OPERAND.contains(lexeme))
    }

    fn ends_in_a_comparison(before: &[Lexeme]) -> bool {
        let is_shift = matches!(before, [.., first, second, Self::ASSIGNMENT] if first == second);
        let operator = before.len().checked_sub(2).map(|start| &before[start..]);
        !is_shift
            && operator.and_then(OperatorToken::read).is_some_and(
                |read| matches!(read, (OperatorToken::Binary(operator), 2) if operator.compares()),
            )
    }
}
