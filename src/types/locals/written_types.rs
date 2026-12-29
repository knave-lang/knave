use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::written_parameters::WrittenExtent;

#[derive(Default)]
pub(in crate::types) struct WrittenTypes {
    extents: FxHashMap<BindingId, WrittenExtent>,
}

impl WrittenTypes {
    pub(in crate::types) fn record(&mut self, local: BindingId, extent: WrittenExtent) {
        self.extents.insert(local, extent);
    }

    pub(in crate::types) fn extent_of(&self, local: BindingId) -> WrittenExtent {
        (self.extents.get(&local).copied()).unwrap_or(WrittenExtent::Nowhere)
    }
}
