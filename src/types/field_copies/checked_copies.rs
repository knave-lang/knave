use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_key::CopyKey;
use super::field_copies::FieldCopies;
use crate::core::BindingId;
use crate::types::typed::{TypedDefinition, TypedModule};

pub(in crate::types) struct CheckedCopies {
    copies: FieldCopies,
    unplaced: FxHashMap<BindingId, Vec<TypedDefinition>>,
}

impl CheckedCopies {
    pub(super) fn new(copied: FxHashSet<BindingId>) -> Self {
        Self {
            copies: FieldCopies::new(copied),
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
                let copies = self.unplaced.remove(&definition.binding);
                module.definitions.push(definition);
                module.definitions.extend(copies.into_iter().flatten());
            }
        }
        module
    }

    pub(in crate::types) fn into_field_copies(self) -> FieldCopies {
        self.copies
    }
}
