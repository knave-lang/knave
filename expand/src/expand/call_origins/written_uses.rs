use rustc_hash::FxHashMap;

use crate::core::{BindingId, ModuleId};
use crate::source::Span;

#[derive(Default)]
pub(super) struct WrittenUses {
    writers: FxHashMap<(BindingId, Span), Vec<ModuleId>>,
}

impl WrittenUses {
    pub(super) fn record(&mut self, used: BindingId, site: Span, writers: Vec<ModuleId>) {
        if !writers.is_empty() {
            (self.writers.entry((used, site)).or_default()).extend(writers);
        }
    }

    pub(super) fn writers_of(&self, used: BindingId, site: Span) -> &[ModuleId] {
        (self.writers.get(&(used, site))).map_or(&[], Vec::as_slice)
    }
}
