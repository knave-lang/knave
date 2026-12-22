use rustc_hash::FxHashMap;

use crate::core::{BindingId, Lambda};

#[derive(Default)]
pub(super) struct AliasParameters {
    binders: FxHashMap<BindingId, Vec<BindingId>>,
}

impl AliasParameters {
    pub(super) fn record(&mut self, alias: BindingId, function: &Lambda) {
        let binders = function.params.iter().map(|param| param.binding).collect();
        self.binders.insert(alias, binders);
    }

    pub(super) fn of(&self, alias: BindingId) -> &[BindingId] {
        self.binders.get(&alias).map_or(&[], Vec::as_slice)
    }

    pub(super) fn count_of(&self, alias: BindingId) -> Option<usize> {
        self.binders.get(&alias).map(Vec::len)
    }
}
