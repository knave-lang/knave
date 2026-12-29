use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::definition_table::DefinitionTable;
use crate::types::fields::{ChangedLabels, PossiblyPrivateRead};
use crate::types::ty::GenericId;

pub(super) struct ChangedPlaces<'p> {
    definitions: &'p DefinitionTable<'p>,
    by_definition: FxHashMap<BindingId, ChangedLabels>,
}

impl<'p> ChangedPlaces<'p> {
    pub(super) fn new(definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            definitions,
            by_definition: FxHashMap::default(),
        }
    }

    pub(super) fn include(&mut self, owner: GenericId, read: &PossiblyPrivateRead) -> bool {
        let definition = (read.member()).and_then(|member| self.definitions.definition(member));
        definition.is_some_and(|definition| {
            (self.by_definition.entry(definition.binding))
                .or_insert_with(|| ChangedLabels::within(&definition.value))
                .contain(owner, read.label())
        })
    }
}
