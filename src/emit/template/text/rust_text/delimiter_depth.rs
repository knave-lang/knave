use super::lexeme::LexemeKind;
use super::lexemes::Lexemes;

#[derive(Default)]
pub(super) struct DelimiterDepth {
    open: usize,
}

impl DelimiterDepth {
    pub(super) fn after(text: &str) -> Self {
        let mut depth = Self::default();
        for lexeme in Lexemes::of(text) {
            depth.pass(lexeme.kind);
        }
        depth
    }

    pub(super) fn pass(&mut self, kind: LexemeKind<'_>) {
        match kind {
            LexemeKind::Parenthesis | LexemeKind::OtherOpening => self.open += 1,
            LexemeKind::Closing => self.open = self.open.saturating_sub(1),
            _ => {}
        }
    }

    pub(super) fn is_top_level(&self) -> bool {
        self.open == 0
    }
}
