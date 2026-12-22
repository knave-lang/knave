use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::caller_types::CallerTypes;
use super::function_uses::FunctionUses;
use super::graph::DefinitionGraph;
use super::ty::{GenericId, Type};
use super::use_agreement::UseAgreement;
use crate::core::BindingId;

pub(super) struct UseResolution<'e> {
    entries: &'e mut BTreeMap<BindingId, FunctionUses>,
    callers: CallerTypes,
}

impl<'e> UseResolution<'e> {
    pub(super) fn new(entries: &'e mut BTreeMap<BindingId, FunctionUses>) -> Self {
        Self {
            entries,
            callers: CallerTypes::default(),
        }
    }

    pub(super) fn one_types(
        mut self,
        graph: &DefinitionGraph,
    ) -> FxHashMap<BindingId, FxHashMap<GenericId, Type>> {
        for component in graph.components().iter().rev() {
            let members: Vec<BindingId> = component
                .iter()
                .filter(|binding| self.entries.contains_key(binding))
                .copied()
                .collect();
            self.resolve_uses(&members);
            self.settle(&members);
        }
        self.callers.into_one_types()
    }

    fn resolve_uses(&mut self, members: &[BindingId]) {
        for member in members {
            let entry = (self.entries.get_mut(member)).expect("every member has an entry");
            entry.uses = (entry.sites.iter())
                .map(|site| self.callers.uses_at(site, entry))
                .collect();
        }
    }

    fn settle(&mut self, members: &[BindingId]) {
        let group: Vec<(BindingId, &FunctionUses)> = (members.iter())
            .map(|member| (*member, &self.entries[member]))
            .collect();
        let agreed = UseAgreement::of(&group, &self.callers);
        if Self::only_literal_defaults(&group, &agreed) {
            self.callers.record(&group, FxHashMap::default());
        } else {
            self.callers.record(&group, agreed);
        }
    }

    fn only_literal_defaults(
        group: &[(BindingId, &FunctionUses)],
        agreed: &FxHashMap<GenericId, Type>,
    ) -> bool {
        agreed.iter().all(|(generic, ty)| {
            (group.iter().flat_map(|(_, entry)| &entry.literal))
                .any(|(id, primitive)| id == generic && *ty == Type::Primitive(*primitive))
        })
    }
}
