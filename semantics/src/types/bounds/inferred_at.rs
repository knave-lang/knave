use rustc_hash::FxHashMap;

use super::bound_origins::{BoundOrigin, BoundOrigins};
use super::inferred_read::{InferredRead, ReadStage};
use crate::source::Span;

#[derive(Clone, Debug, Default)]
pub(in crate::types) struct InferredAt(Vec<InferredRead>);

impl InferredAt {
    pub(in crate::types) fn of(origins: &BoundOrigins) -> Self {
        let reads = origins.as_slice().iter().filter_map(|origin| match origin {
            BoundOrigin::InferredRead(read) => Some(*read),
            _ => None,
        });
        Self(reads.collect())
    }

    pub(in crate::types) fn is_inferred(&self) -> bool {
        !self.0.is_empty()
    }

    pub(in crate::types) fn first(&self) -> Option<Span> {
        self.0.first().map(InferredRead::read)
    }

    pub(in crate::types) fn spans(&self) -> impl Iterator<Item = Span> + '_ {
        self.0.iter().map(InferredRead::read)
    }

    pub(in crate::types) fn reads(&self) -> impl Iterator<Item = &InferredRead> {
        self.0.iter()
    }

    pub(in crate::types) fn waits_to_settle(&self) -> bool {
        (self.0.iter()).any(|read| read.stage() == ReadStage::Generalized)
    }

    pub(in crate::types) fn retain_unsettled<V>(&mut self, settled: &FxHashMap<Span, V>) {
        self.0.retain(|read| !settled.contains_key(&read.read()));
    }
}
