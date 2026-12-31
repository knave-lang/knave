use std::collections::BTreeSet;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::ty::{Bound, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StructuralUse {
    pub trait_binding: BindingId,
    pub head: BindingId,
}

#[derive(Clone)]
pub(in crate::types) struct ImplBoundUse {
    pub bound: Bound,
    pub implementor: Type,
}

#[derive(Default)]
pub struct StructuralUses {
    by_definition: FxHashMap<BindingId, BTreeSet<StructuralUse>>,
    impl_uses: Vec<ImplBoundUse>,
    reported_path_clashes: FxHashSet<StructuralUse>,
}

impl StructuralUses {
    pub fn of_definitions<'u>(
        &'u self,
        definitions: impl IntoIterator<Item = &'u BindingId>,
    ) -> BTreeSet<StructuralUse> {
        definitions
            .into_iter()
            .filter_map(|definition| self.by_definition.get(definition))
            .flatten()
            .copied()
            .collect()
    }

    pub(in crate::types) fn record_impl_use(&mut self, used: ImplBoundUse) {
        self.impl_uses.push(used);
    }

    pub(in crate::types) fn impl_uses(&self) -> &[ImplBoundUse] {
        &self.impl_uses
    }

    pub(in crate::types) fn record_path_clash_and_check_if_first(
        &mut self,
        clash: StructuralUse,
    ) -> bool {
        self.reported_path_clashes.insert(clash)
    }

    pub(in crate::types) fn record(&mut self, definitions: &[BindingId], used: StructuralUse) {
        for definition in definitions {
            self.by_definition
                .entry(*definition)
                .or_default()
                .insert(used);
        }
    }
}
