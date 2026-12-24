use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::FieldReader;

pub(in crate::types) struct CopyingDefinitions {
    pub(in crate::types) copying: FxHashSet<BindingId>,
    pub(in crate::types) withheld: FxHashSet<BindingId>,
    pub(in crate::types) open_reads: FxHashSet<Span>,
    pub(in crate::types) differing_reads: FxHashSet<Span>,
}

impl CopyingDefinitions {
    pub(in crate::types) fn open_read(&self, reader: &FieldReader) -> Option<Span> {
        let mut reads = reader.inferred_at.spans();
        reads.find(|read| self.open_reads.contains(read))
    }

    pub(in crate::types) fn has_differing_read(&self, reader: &FieldReader) -> bool {
        let mut reads = reader.inferred_at.spans();
        reads.any(|read| self.differing_reads.contains(&read))
    }
}
