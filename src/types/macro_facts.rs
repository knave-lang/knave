use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::macro_origins::MacroOrigins;
use crate::source::Span;

pub struct MacroFacts {
    origins: MacroOrigins,
    field_readers: FxHashMap<Span, Rc<str>>,
}

impl MacroFacts {
    pub(super) fn new(origins: MacroOrigins, field_readers: FxHashMap<Span, Rc<str>>) -> Self {
        Self {
            origins,
            field_readers,
        }
    }

    pub fn is_introduced_by_the_prelude(&self, span: Span) -> bool {
        self.origins.is_introduced_by_the_prelude(span)
    }

    pub fn field_reader(&self, field_read: Span) -> Option<&Rc<str>> {
        self.field_readers.get(&field_read)
    }
}
