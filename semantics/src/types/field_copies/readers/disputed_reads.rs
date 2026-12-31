use rustc_hash::FxHashSet;

use crate::source::Span;
use crate::types::fields::FieldReader;

pub(in crate::types) struct DisputedReads {
    open: FxHashSet<Span>,
    differing: FxHashSet<Span>,
}

impl DisputedReads {
    pub(in crate::types::field_copies) fn new(
        open: FxHashSet<Span>,
        differing: FxHashSet<Span>,
    ) -> Self {
        Self { open, differing }
    }

    pub(in crate::types) fn open_read(&self, reader: &FieldReader) -> Option<Span> {
        let mut reads = reader.inferred_at.spans();
        reads.find(|read| self.open.contains(read))
    }

    pub(in crate::types) fn holds_differing_read(&self, reader: &FieldReader) -> bool {
        let mut reads = reader.inferred_at.spans();
        reads.any(|read| self.differing.contains(&read))
    }
}
