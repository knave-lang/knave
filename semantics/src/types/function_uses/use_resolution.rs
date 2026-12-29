use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::caller_types::CallerTypes;
use super::function_uses::FunctionUses;
use super::use_agreement::UseAgreement;
use crate::core::BindingId;
use crate::types::graph::DefinitionGraph;
use crate::types::ty::{GenericId, Type};

type Substitutions = FxHashMap<BindingId, FxHashMap<GenericId, Type>>;

pub(in crate::types) struct ResolvedUses {
    pub(in crate::types) entries: BTreeMap<BindingId, FunctionUses>,
    pub(in crate::types) substitutions: Substitutions,
}

pub(in crate::types) struct UseResolution {
    entries: BTreeMap<BindingId, FunctionUses>,
    callers: CallerTypes,
}

impl UseResolution {
    pub(in crate::types) fn new(entries: BTreeMap<BindingId, FunctionUses>) -> Self {
        Self {
            entries,
            callers: CallerTypes::default(),
        }
    }

    pub(in crate::types) fn resolve(mut self, graph: &DefinitionGraph) -> ResolvedUses {
        for component in graph.components().iter().rev() {
            let members: Vec<BindingId> = component
                .iter()
                .filter(|binding| self.entries.contains_key(binding))
                .copied()
                .collect();
            self.resolve_uses(&members);
            self.settle(&members);
        }
        ResolvedUses {
            entries: self.entries,
            substitutions: self.callers.into_one_types(),
        }
    }

    fn resolve_uses(&mut self, members: &[BindingId]) {
        let callers = &self.callers;
        for member in members {
            let entry = (self.entries.get_mut(member)).expect("every member has an entry");
            entry.resolve(|site, target| callers.use_at(site, target));
        }
    }

    fn settle(&mut self, members: &[BindingId]) {
        let group: Vec<(BindingId, &FunctionUses)> = (members.iter())
            .map(|member| (*member, &self.entries[member]))
            .collect();
        let agreed = UseAgreement::of(&group);
        if Self::only_literal_defaults(&group, &agreed) {
            self.callers.record(&group, &FxHashMap::default());
        } else {
            self.callers.record(&group, &agreed);
        }
    }

    fn only_literal_defaults(
        group: &[(BindingId, &FunctionUses)],
        agreed: &FxHashMap<GenericId, Type>,
    ) -> bool {
        agreed.iter().all(|(generic, ty)| {
            (group.iter()).any(|(_, entry)| entry.target().literals().defaults_to(*generic, ty))
        })
    }
}
