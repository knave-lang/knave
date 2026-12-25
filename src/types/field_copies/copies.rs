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
    checked: FxHashMap<CopyKey, BindingId>,
    started: CopiedBindings,
    pub placed: PlacedCopies,
}

impl FieldCopies {
    pub(super) fn new(plan: Rc<CopyPlan>, started: CopiedBindings) -> Self {
        Self {
            plan,
            started,
            ..Self::default()
        }
    }

    pub(super) fn add(&mut self, key: CopyKey, copy: BindingId) {
        self.checked.insert(key, copy);
    }

    pub(in crate::types) fn plan(&self) -> Rc<CopyPlan> {
        Rc::clone(&self.plan)
    }

    pub fn is_copied(&self, reader: BindingId) -> bool {
        self.plan.copying().contains(&reader)
    }

    pub fn replaced(&self) -> FxHashSet<BindingId> {
        self.checked.keys().map(|key| key.reader).collect()
    }

    pub(in crate::types) fn started(&self) -> &CopiedBindings {
        &self.started
    }

    pub(super) fn in_binding_order(&self) -> Vec<(CopyKey, BindingId)> {
        let mut copies: Vec<(CopyKey, BindingId)> = (self.checked.iter())
            .map(|(key, copy)| (key.clone(), *copy))
            .collect();
        copies.sort_unstable_by_key(|(_, copy)| *copy);
        copies
    }
}
