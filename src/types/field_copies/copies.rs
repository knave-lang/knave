use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::copied_bindings::CopiedBindings;
use super::copy_key::CopyKey;
use super::copy_plan::CopyPlan;
use super::placed_copies::PlacedCopies;
use crate::core::BindingId;

#[derive(Default)]
pub struct FieldCopies {
    plan: Rc<CopyPlan>,
    by_key: FxHashMap<CopyKey, BindingId>,
    copied: CopiedBindings,
    pub placed: PlacedCopies,
}

impl FieldCopies {
    pub(super) fn new(plan: Rc<CopyPlan>, copied: CopiedBindings) -> Self {
        Self {
            plan,
            copied,
            ..Self::default()
        }
    }

    pub(super) fn add(&mut self, key: CopyKey, copy: BindingId) {
        self.by_key.insert(key, copy);
    }

    pub(in crate::types) fn plan(&self) -> Rc<CopyPlan> {
        Rc::clone(&self.plan)
    }

    pub fn is_copied(&self, reader: BindingId) -> bool {
        self.plan.copying().contains(&reader)
    }

    pub fn replaced(&self) -> FxHashSet<BindingId> {
        self.by_key.keys().map(|key| key.reader).collect()
    }

    pub(in crate::types) fn copied(&self) -> &CopiedBindings {
        &self.copied
    }

    pub(super) fn in_binding_order(&self) -> Vec<(CopyKey, BindingId)> {
        let mut copies: Vec<(CopyKey, BindingId)> = (self.by_key.iter())
            .map(|(key, copy)| (key.clone(), *copy))
            .collect();
        copies.sort_unstable_by_key(|(_, copy)| *copy);
        copies
    }
}
