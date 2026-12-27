use rustc_hash::FxHashSet;

use super::fresh_lifetimes::FreshLifetimes;
use super::outer_reference::OuterReference;
use super::types::LifetimeScope;
use crate::core::BindingId;
use crate::types::{Parameterized, ResultRegions, StoredLenders, TypedBinder};

pub struct OuterReferences {
    elided: FxHashSet<BindingId>,
    joined: FxHashSet<BindingId>,
    shared: OuterReference,
}

impl OuterReferences {
    pub fn lending_content_alone<L: Parameterized>(regions: &ResultRegions<'_, L>) -> Self {
        Self {
            elided: regions.lending_content_alone(),
            joined: FxHashSet::default(),
            shared: OuterReference::Elided,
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

    pub fn sharing_reassigned<L: Parameterized>(
        mut self,
        regions: &ResultRegions<'_, L>,
        fresh: &FreshLifetimes,
    ) -> Self {
        let reassigned = regions.reassigned();
        self.joined = self.elided.intersection(&reassigned).copied().collect();
        if self.joined.len() > 1 {
            self.shared = OuterReference::Named(fresh.issue());
        }
        self
    }

    pub fn scope_of(&self, parameter: &TypedBinder, scope: LifetimeScope) -> LifetimeScope {
        if self.joined.contains(&parameter.binding) {
            scope.with_outer_reference(Some(self.shared.clone()))
        } else if self.elided.contains(&parameter.binding) {
            scope.with_outer_reference(Some(OuterReference::Elided))
        } else {
            scope
        }
    }
}
