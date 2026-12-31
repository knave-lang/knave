pub(super) struct Lexeme<'a> {
    pub(super) kind: LexemeKind<'a>,
    pub(super) start: usize,
    pub(super) end: usize,
}

#[derive(Clone, Copy)]
pub(super) enum LexemeKind<'a> {
    Parenthesis,
    OtherOpening,
    Closing,
    Comma,
    Range,
    Space,
    String(&'a str),
    Character,
    UnclosedLiteral,
    Word,
}

impl LexemeKind<'_> {
    pub(super) fn is_literal(self) -> bool {
        matches!(
            self,
            Self::String(_) | Self::Character | Self::UnclosedLiteral
        )
    }
}
