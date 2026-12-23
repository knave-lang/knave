use crate::source::{LineStarts, TextPosition};

pub struct RustPositions<'a> {
    code: &'a str,
    line_starts: LineStarts,
    line: usize,
}

impl<'a> RustPositions<'a> {
    pub fn new(code: &'a str) -> Self {
        Self {
            code,
            line_starts: LineStarts::of(code),
            line: 1,
        }
    }

    pub fn end(&mut self, offset: usize) -> TextPosition {
        let later_starts = &self.line_starts.offsets()[self.line..];
        self.line += later_starts
            .iter()
            .take_while(|start| **start as usize <= offset)
            .count();
        self.position(self.line, offset)
    }

    pub fn start_before_end(&self, offset: usize) -> TextPosition {
        let starts = &self.line_starts.offsets()[..self.line];
        let later_lines = starts
            .iter()
            .rev()
            .take_while(|start| **start as usize > offset)
            .count();
        self.position(self.line - later_lines, offset)
    }

    fn position(&self, line: usize, offset: usize) -> TextPosition {
        let line_start = self.line_starts.offsets()[line - 1] as usize;
        let before = &self.code[line_start..offset];
        let characters = if before.is_ascii() {
            before.len()
        } else {
            before.chars().count()
        };
        TextPosition::new(line, characters + 1)
    }
}
