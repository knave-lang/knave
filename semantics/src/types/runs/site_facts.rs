use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::source::Span;
use crate::types::settled_read::SettledRead;
use crate::types::settlement::PrivateReadVerdict;

#[derive(Clone, Default)]
pub(in crate::types) struct SiteFacts {
    vector_bases: FxHashSet<Span>,
    settled_reads: Rc<FxHashMap<Span, SettledRead>>,
    private_reads: PrivateReadVerdict,
}

impl SiteFacts {
    pub(super) fn is_empty(&self) -> bool {
        self.vector_bases.is_empty() && self.settled_reads.is_empty()
    }

    pub(in crate::types) fn vector_bases(&self) -> &FxHashSet<Span> {
        &self.vector_bases
    }

    pub(in crate::types) fn settled_reads(&self) -> &Rc<FxHashMap<Span, SettledRead>> {
        &self.settled_reads
    }

    pub(super) fn add_vector_bases(&mut self, found: FxHashSet<Span>) {
        self.vector_bases.extend(found);
    }

    pub(super) fn settle_reads(&mut self, reads: FxHashMap<Span, SettledRead>) {
        self.settled_reads = Rc::new(reads);
    }

    pub(in crate::types) fn private_reads(&self) -> &PrivateReadVerdict {
        &self.private_reads
    }

    pub(super) fn judge_private_reads(&mut self, verdict: PrivateReadVerdict) {
        self.private_reads = verdict;
    }
}
