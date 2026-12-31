use std::iter::Peekable;

use super::super::argument_start::ArgumentStart;
use super::super::open_delimiter::OpenDelimiter;
use super::lexeme::{Lexeme, LexemeKind};
use super::lexemes::Lexemes;

pub(super) struct OpenCalls<'a> {
    text: &'a str,
    unread: Peekable<Lexemes<'a>>,
    open: Vec<OpenDelimiter<'a>>,
}

impl<'a> OpenCalls<'a> {
    pub(super) fn of(text: &'a str) -> Self {
        Self {
            text,
            unread: Lexemes::of(text).peekable(),
            open: Vec::new(),
        }
    }

    pub(super) fn advance_to(&mut self, mark: usize) -> Option<ArgumentStart<'a>> {
        while let Some(lexeme) = self.unread.next_if(|lexeme| lexeme.end <= mark) {
            self.pass(&lexeme);
        }
        if self.is_inside_a_literal(mark) {
            return None;
        }
        ArgumentStart::after(self.open.last()?, &self.text[..mark])
    }

    fn pass(&mut self, lexeme: &Lexeme<'a>) {
        match lexeme.kind {
            LexemeKind::Parenthesis => self.open(Some(&self.text[..lexeme.start])),
            LexemeKind::OtherOpening => self.open(None),
            LexemeKind::Closing => {
                self.open.pop();
            }
            LexemeKind::UnclosedLiteral => self.open.clear(),
            LexemeKind::Comma => self.change_innermost(OpenDelimiter::count_argument),
            LexemeKind::String(text) => self.change_innermost(|open| open.hold_text(text)),
            _ => {}
        }
    }

    fn open(&mut self, called_after: Option<&'a str>) {
        self.open.push(OpenDelimiter::new(called_after));
    }

    fn change_innermost(&mut self, change: impl FnOnce(&mut OpenDelimiter<'a>)) {
        if let Some(innermost) = self.open.last_mut() {
            change(innermost);
        }
    }

    fn is_inside_a_literal(&mut self, mark: usize) -> bool {
        self.unread
            .peek()
            .is_some_and(|lexeme| lexeme.kind.is_literal() && lexeme.start < mark)
    }
}
