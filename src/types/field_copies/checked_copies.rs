use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::copied_bindings::CopiedBindings;
use super::copies::FieldCopies;
use super::copy_key::CopyKey;
use super::copy_plan::CopyPlan;
use crate::core::BindingId;
use crate::types::typed::{TypedDefinition, TypedModule};

pub(in crate::types) struct CheckedCopies {
    copies: FieldCopies,
    unplaced: FxHashMap<BindingId, Vec<TypedDefinition>>,
}

impl CheckedCopies {
    pub(super) fn new(plan: Rc<CopyPlan>, copied: CopiedBindings) -> Self {
        Self {
            copies: FieldCopies::new(plan, copied),
            unplaced: FxHashMap::default(),
        }
    }

    pub(super) fn add(&mut self, key: CopyKey, copy: TypedDefinition) {
        self.copies.add(key.clone(), copy.binding);
        self.unplaced.entry(key.reader).or_default().push(copy);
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
        self.copies
    }
}
