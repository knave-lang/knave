use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::checked_bindings::CheckedBindings;
use super::copied_bindings::CopiedBindings;
use super::copies::FieldCopies;
use super::copy_key::CopyKey;
use crate::core::BindingId;
use crate::types::field_copies::CopyPlan;
use crate::types::typed::{TypedDefinition, TypedModule};

pub(in crate::types) struct CheckedCopies {
    plan: Rc<CopyPlan>,
    started: CopiedBindings,
    checked: CheckedBindings,
    unplaced: FxHashMap<BindingId, Vec<TypedDefinition>>,
    failed: Vec<BindingId>,
}

impl CheckedCopies {
    pub(super) fn new(plan: Rc<CopyPlan>, started: CopiedBindings) -> Self {
        Self {
            plan,
            started,
            checked: CheckedBindings::default(),
            unplaced: FxHashMap::default(),
            failed: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, key: CopyKey, copy: TypedDefinition) {
        let copies = self.unplaced.entry(key.reader()).or_default();
        self.checked.add(key, copy.binding);
        copies.push(copy);
    }

    pub(super) fn fail(&mut self, copies: &[BindingId]) {
        self.failed.extend_from_slice(copies);
    }

    pub(in crate::types) fn failed(&self) -> &[BindingId] {
        &self.failed
    }

    pub(in crate::types) fn place_in(&mut self, mut module: TypedModule) -> TypedModule {
        if !self.unplaced.is_empty() {
            let written = std::mem::take(&mut module.definitions);
            for definition in written {
                let mut copies = self.take_copies_of(definition.binding);
                module.definitions.push(definition);
                module.definitions.append(&mut copies);
            }
        }
        module
    }

    fn take_copies_of(&mut self, reader: BindingId) -> Vec<TypedDefinition> {
        let mut copies = self.unplaced.remove(&reader).unwrap_or_default();
        copies.sort_unstable_by_key(|copy| copy.binding);
        copies
    }

    pub(in crate::types) fn into_field_copies(self) -> FieldCopies {
        FieldCopies::new(self.plan, self.started, self.checked)
    }
}
