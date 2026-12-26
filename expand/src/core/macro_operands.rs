use super::lexeme::Lexeme;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroOperands {
    whole: Vec<usize>,
    nested: Vec<usize>,
}

impl MacroOperands {
    const BEFORE_AN_OPERAND: [Lexeme<'static>; 6] = [
        Lexeme::Symbol('('),
        Lexeme::Symbol('['),
        Lexeme::Symbol('{'),
        Lexeme::Symbol(','),
        Lexeme::Symbol('='),
        Lexeme::Symbol('&'),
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
                Lexeme::Argument(index) if depth == 1 && Self::stands_alone(group, position) => {
                    found.whole.push(*index);
                }
                Lexeme::Argument(index) => found.nested.push(*index),
                _ => {}
            }
        }
        found
    }

    pub fn hold_whole(&self, argument: usize) -> bool {
        self.whole.contains(&argument)
    }

    pub fn hold_nested(&self, argument: usize) -> bool {
        self.nested.contains(&argument)
    }

    fn stands_alone(group: &[Lexeme], position: usize) -> bool {
        let before = position.checked_sub(1).and_then(|before| group.get(before));
        let after = group.get(position + 1);
        before.is_some_and(|lexeme| Self::BEFORE_AN_OPERAND.contains(lexeme))
            && after.is_some_and(|lexeme| Self::AFTER_AN_OPERAND.contains(lexeme))
    }
}
