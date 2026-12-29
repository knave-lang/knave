use super::lexeme::Lexeme;

pub(super) struct ClosedRanges;

impl ClosedRanges {
    const DOT: Lexeme<'static> = Lexeme::Symbol('.');
    const INCLUSIVE: Lexeme<'static> = Lexeme::Symbol('=');
    const OPERAND_FOLLOWERS: &'static str = ")]},;";
    const LIMIT: Lexeme<'static> = Lexeme::Number("0");

    pub fn of<'t>(lexemes: &[Lexeme<'t>]) -> Vec<Lexeme<'t>> {
        let mut closed = Vec::with_capacity(lexemes.len());
        for (position, lexeme) in lexemes.iter().enumerate() {
            let (before, after) = (&lexemes[..position], &lexemes[position..]);
            if Self::starts_an_open_range(before, after)
                || Self::follows_an_open_range(before, *lexeme)
            {
                closed.push(Self::LIMIT);
            }
            closed.push(*lexeme);
        }
        if Self::ends_with_a_range(lexemes) {
            closed.push(Self::LIMIT);
        }
        closed
    }

    fn starts_an_open_range(before: &[Lexeme<'_>], after: &[Lexeme<'_>]) -> bool {
        after.starts_with(&[Self::DOT, Self::DOT])
            && !before
                .last()
                .is_some_and(|previous| previous.ends_operand())
    }

    fn follows_an_open_range(before: &[Lexeme<'_>], lexeme: Lexeme<'_>) -> bool {
        Self::ends_with_a_range(before)
            && matches!(lexeme, Lexeme::Symbol(symbol) if Self::OPERAND_FOLLOWERS.contains(symbol))
    }

    fn ends_with_a_range(lexemes: &[Lexeme<'_>]) -> bool {
        let range = lexemes.strip_suffix(&[Self::INCLUSIVE]).unwrap_or(lexemes);
        range.ends_with(&[Self::DOT, Self::DOT])
    }
}
