use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub struct RecordedReads {
    macro_fields: FxHashMap<Span, Rc<str>>,
    coerced_locals: FxHashSet<BindingId>,
}

impl RecordedReads {
    pub(in crate::types) fn record_macro_field_read(&mut self, read: Span, macro_name: Rc<str>) {
        self.macro_fields.insert(read, macro_name);
    }

    pub(in crate::types) fn record_coerced_local(&mut self, local: Option<BindingId>) {
        self.coerced_locals.extend(local);
    }

    pub fn macro_that_reads_a_field_at(&self, read: Span) -> Option<&Rc<str>> {
        self.macro_fields.get(&read)
    }

    pub fn coerced_locals(&self) -> &FxHashSet<BindingId> {
        &self.coerced_locals
    }
}
