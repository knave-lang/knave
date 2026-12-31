use super::delimiter_depth::DelimiterDepth;
use super::lexeme::{Lexeme, LexemeKind};
use super::lexemes::Lexemes;

pub(super) struct TopLevelTokens<'a> {
    text: &'a str,
    depth: DelimiterDepth,
    start: Option<usize>,
    tokens: Vec<&'a str>,
}

impl<'a> TopLevelTokens<'a> {
    pub(super) fn of(text: &'a str) -> Vec<&'a str> {
        let mut found = Self {
            text,
            depth: DelimiterDepth::default(),
            start: None,
            tokens: Vec::new(),
        };
        for lexeme in Lexemes::of(text) {
            found.pass(&lexeme);
        }
        found.end_token(text.len());
        found.tokens
    }

    fn pass(&mut self, lexeme: &Lexeme<'a>) {
        match lexeme.kind {
            LexemeKind::Space if self.depth.is_top_level() => self.end_token(lexeme.start),
            LexemeKind::Range if self.depth.is_top_level() => {
                self.end_token(lexeme.start);
                self.tokens.push(&self.text[lexeme.start..lexeme.end]);
            }
            kind => {
                self.start.get_or_insert(lexeme.start);
                self.depth.pass(kind);
            }
        }
    }

    fn end_token(&mut self, end: usize) {
        if let Some(start) = self.start.take() {
            self.tokens.push(&self.text[start..end]);
        }
    }
}
