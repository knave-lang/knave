use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::emit::item_lifetimes::ItemLifetimes;
use crate::types::TypedProgram;

#[derive(Clone, Default)]
pub(in crate::emit) struct LifetimeNames {
    names: FxHashMap<BindingId, String>,
    elided: FxHashSet<BindingId>,
}

impl LifetimeNames {
    pub(in crate::emit) fn new(names: FxHashMap<BindingId, String>) -> Self {
        Self {
            names,
            elided: FxHashSet::default(),
        }
    }

    pub(in crate::emit) fn eliding(mut self, lifetimes: impl Iterator<Item = BindingId>) -> Self {
        self.elided.extend(lifetimes);
        self
    }

    pub(super) fn name_of(&self, lifetime: BindingId, program: &TypedProgram) -> Option<String> {
        if self.elided.contains(&lifetime) {
            return None;
        }
        let name = self.names.get(&lifetime).cloned();
        Some(name.unwrap_or_else(|| ItemLifetimes::new(program).name_of(lifetime)))
    }

    pub(super) fn taken(&self) -> impl Iterator<Item = &String> {
        self.names.values()
    }
}
