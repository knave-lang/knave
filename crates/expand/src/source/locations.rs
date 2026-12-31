use std::cell::RefCell;

use rustc_hash::FxHashMap;

use super::slots::SourceSlots;
use super::{LineStarts, SourceId, Span, TextPosition};

pub struct SourceLocations<'m> {
    slots: &'m SourceSlots,
    line_starts: &'m RefCell<FxHashMap<SourceId, LineStarts>>,
}

impl<'m> SourceLocations<'m> {
    pub(super) fn new(
        slots: &'m SourceSlots,
        line_starts: &'m RefCell<FxHashMap<SourceId, LineStarts>>,
    ) -> Self {
        Self { slots, line_starts }
    }

    pub fn named(&self, span: Span) -> String {
        let name = self.slots.file(span.source()).name();
        format!("{name}:{}", self.start_of(span))
    }

    pub fn start_of(&self, span: Span) -> TextPosition {
        let source = span.source();
        self.line_starts
            .borrow_mut()
            .entry(source)
            .or_insert_with(|| LineStarts::of(self.slots.file(source).text()))
            .position(span.range().start)
    }
}
