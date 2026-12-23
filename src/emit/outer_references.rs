use rustc_hash::FxHashSet;

use super::types::LifetimeScope;
use crate::core::BindingId;
use crate::types::{Parameterized, ResultRegions, StoredLenders, TypedBinder};

pub struct OuterReferences {
    elided: FxHashSet<BindingId>,
}

impl OuterReferences {
    pub fn of_store_targets<L: Parameterized>(regions: &ResultRegions<'_, L>) -> Self {
        Self {
            elided: regions.store_only_targets(),
        }
    }

    pub fn with_lenders(
        mut self,
        lenders: &StoredLenders,
        function: BindingId,
        parameters: &[TypedBinder],
    ) -> Self {
        let lending = (parameters.iter().enumerate())
            .filter(|(position, _)| lenders.include(function, *position))
            .map(|(_, parameter)| parameter.binding);
        self.elided.extend(lending);
        self
    }

    pub fn scope_of(&self, parameter: &TypedBinder, scope: LifetimeScope) -> LifetimeScope {
        if self.elided.contains(&parameter.binding) {
            scope.eliding_outer_reference()
        } else {
            scope
        }
    }
}
