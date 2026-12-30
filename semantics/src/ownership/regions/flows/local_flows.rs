use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{TypedLambda, TypedMatch};

pub struct LocalFlows {
    parameters: FxHashSet<BindingId>,
    aliases: FxHashMap<BindingId, FxHashSet<BindingId>>,
}

impl LocalFlows {
    pub fn in_function(lambda: &TypedLambda) -> Self {
        Self {
            parameters: lambda.params.iter().map(|param| param.binding).collect(),
            aliases: FxHashMap::default(),
        }
    }

    pub fn of(&self, binding: BindingId) -> FxHashSet<BindingId> {
        if self.is_a_parameter(binding) {
            FxHashSet::from_iter([binding])
        } else {
            self.aliases.get(&binding).cloned().unwrap_or_default()
        }
    }

    pub fn is_a_parameter(&self, binding: BindingId) -> bool {
        self.parameters.contains(&binding)
    }

    pub fn bind(&mut self, binding: BindingId, flows: FxHashSet<BindingId>) {
        self.aliases.insert(binding, flows);
    }

    pub fn bind_patterns_of(&mut self, matched: &TypedMatch, checked: &FxHashSet<BindingId>) {
        for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
            self.bind(binder.binding, checked.clone());
        }
    }
}
