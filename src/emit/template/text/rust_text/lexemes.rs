use std::str::Chars;

use super::lexeme::{Lexeme, LexemeKind};

pub(super) struct Lexemes<'a> {
    text: &'a str,
    unread: Chars<'a>,
}

impl<'a> Lexemes<'a> {
    const STRING_QUOTE: char = '"';
    const CHARACTER_QUOTE: char = '\'';
    const ESCAPE: char = '\\';
    const POINT: char = '.';

    pub(super) fn of(text: &'a str) -> Self {
        Self {
            text,
            unread: text.chars(),
        }
    }

    fn read(&mut self, first: char) -> LexemeKind<'a> {
        match first {
            '(' => LexemeKind::Parenthesis,
            '[' | '{' => LexemeKind::OtherOpening,
            ')' | ']' | '}' => LexemeKind::Closing,
            ',' => LexemeKind::Comma,
            Self::STRING_QUOTE => self.read_literal(first, LexemeKind::String),
            Self::CHARACTER_QUOTE if self.opens_a_character() => {
                self.read_literal(first, |_| LexemeKind::Character)
            }
            Self::POINT if self.unread.as_str().starts_with(Self::POINT) => {
                self.skip(Self::POINT.len_utf8());
                LexemeKind::Range
            }
            _ if first.is_whitespace() => LexemeKind::Space,
            _ => self.read_word(),
        }
    }

    fn opens_a_character(&self) -> bool {
        let unread = self.unread.as_str();
        unread.starts_with(Self::ESCAPE) || unread.chars().nth(1) == Some(Self::CHARACTER_QUOTE)
    }

    fn read_literal(
        &mut self,
        quote: char,
        closed: fn(&'a str) -> LexemeKind<'a>,
    ) -> LexemeKind<'a> {
        let unread = self.unread.as_str();
        let Some(length) = Self::length_to_closing(unread, quote) else {
            self.skip(unread.len());
            return LexemeKind::UnclosedLiteral;
        };
        self.skip(length + quote.len_utf8());
        closed(&unread[..length])
    }

    fn length_to_closing(unread: &str, quote: char) -> Option<usize> {
        let mut escaped = false;
        unread.find(|character| {
            let closes = character == quote && !escaped;
            escaped = character == Self::ESCAPE && !escaped;
            closes
        })
    }

    fn read_word(&mut self) -> LexemeKind<'a> {
        let unread = self.unread.as_str().as_bytes();
        let length = unread
            .iter()
            .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
            .count();
        self.skip(length);
        LexemeKind::Word
    }

    fn skip(&mut self, length: usize) {
        self.unread = self.unread.as_str()[length..].chars();
    }

    fn read_length(&self) -> usize {
        self.text.len() - self.unread.as_str().len()
    }
}

impl<'a> Iterator for Lexemes<'a> {
    type Item = Lexeme<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.read_length();
        let first = self.unread.next()?;
        let kind = self.read(first);
        let end = self.read_length();
        Some(Lexeme { kind, start, end })
    }
}
