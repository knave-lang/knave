use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{TypedLambda, TypedMatch};

pub(super) struct LocalFlows {
    parameters: FxHashSet<BindingId>,
    aliases: FxHashMap<BindingId, FxHashSet<BindingId>>,
    closure_results: FxHashMap<BindingId, FxHashSet<BindingId>>,
}

impl LocalFlows {
    pub(super) fn in_function(lambda: &TypedLambda) -> Self {
        Self {
            parameters: lambda.params.iter().map(|param| param.binding).collect(),
            aliases: FxHashMap::default(),
            closure_results: FxHashMap::default(),
        }
    }

    pub(super) fn of(&self, binding: BindingId) -> FxHashSet<BindingId> {
        if self.parameters.contains(&binding) {
            FxHashSet::from_iter([binding])
        } else {
            self.aliases.get(&binding).cloned().unwrap_or_default()
        }
    }

    pub(super) fn of_calls_of(&self, closure: BindingId) -> FxHashSet<BindingId> {
        (self.closure_results.get(&closure).cloned()).unwrap_or_default()
    }

    pub(super) fn bind(&mut self, binding: BindingId, flows: FxHashSet<BindingId>) {
        self.aliases.insert(binding, flows);
    }

    pub(super) fn bind_calls_of(&mut self, closure: BindingId, results: FxHashSet<BindingId>) {
        self.closure_results.insert(closure, results);
    }

    pub(super) fn bind_patterns_of(
        &mut self,
        matched: &TypedMatch,
        checked: &FxHashSet<BindingId>,
    ) {
        for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
            self.bind(binder.binding, checked.clone());
        }
    }
}
