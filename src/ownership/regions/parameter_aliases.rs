use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::TypedLambda;

pub(super) struct ParameterAliases {
    parameters: FxHashSet<BindingId>,
    aliases: FxHashMap<BindingId, FxHashSet<BindingId>>,
}

impl ParameterAliases {
    pub(super) fn in_body_of(lambda: &TypedLambda) -> Self {
        Self {
            parameters: lambda.params.iter().map(|param| param.binding).collect(),
            aliases: FxHashMap::default(),
        }
    }

    pub(super) fn of(&self, binding: BindingId) -> FxHashSet<BindingId> {
        if self.parameters.contains(&binding) {
            FxHashSet::from_iter([binding])
        } else {
            self.aliases.get(&binding).cloned().unwrap_or_default()
        }
    }

    pub(super) fn widen(&mut self, binding: BindingId, flows: &FxHashSet<BindingId>) -> bool {
        let known = self.aliases.entry(binding).or_default();
        let widened = !flows.is_subset(known);
        known.extend(flows);
        widened
    }

    pub(super) fn replace(&mut self, binding: BindingId, flows: FxHashSet<BindingId>) {
        self.aliases.insert(binding, flows);
    }
}
