use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::FieldReader;

pub(in crate::types) struct CopyingDefinitions {
    pub(in crate::types) copying: FxHashSet<BindingId>,
    pub(in crate::types) blocked: FxHashSet<BindingId>,
    pub(in crate::types) open_reads: FxHashSet<Span>,
}

impl CopyingDefinitions {
    pub(in crate::types) fn blocking_read(&self, reader: &FieldReader) -> Option<Span> {
        if !self.blocked.contains(&reader.binding) {
            return None;
        }
        let mut reads = reader.inferred_at.spans();
        let open = reads.find(|read| self.open_reads.contains(read));
        open.or_else(|| reader.inferred_at.first())
    }
}
