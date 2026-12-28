use rustc_hash::{FxHashMap, FxHashSet};

use super::fresh_lifetimes::FreshLifetimes;
use super::types::{LifetimeScope, OuterReference};
use crate::core::BindingId;
use crate::types::{Parameterized, ResultRegions, StoredLenders, TypedBinder};

pub struct OuterReferences {
    elided_layers: FxHashMap<BindingId, usize>,
    joined: FxHashSet<BindingId>,
    shared: OuterReference,
}

impl OuterReferences {
    const OUTERMOST: usize = 1;

    pub fn left_untied<L: Parameterized>(regions: &ResultRegions<'_, L>) -> Self {
        Self {
            elided_layers: regions.untied_references(),
            joined: FxHashSet::default(),
            shared: OuterReference::Elided {
                layers: Self::OUTERMOST,
            },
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
        for lender in lending {
            self.elided_layers.entry(lender).or_insert(Self::OUTERMOST);
        }
        self
    }

    pub fn sharing_reassigned<L: Parameterized>(
        mut self,
        regions: &ResultRegions<'_, L>,
        fresh: &FreshLifetimes,
    ) -> Self {
        let reassigned = regions.reassigned();
        self.joined = (reassigned.into_iter())
            .filter(|parameter| self.elided_layers.contains_key(parameter))
            .collect();
        if self.joined.len() > 1 {
            self.shared = OuterReference::Named(fresh.issue());
        }
        self
    }

    pub fn scope_of(&self, parameter: &TypedBinder, scope: LifetimeScope) -> LifetimeScope {
        if self.joined.contains(&parameter.binding) {
            LifetimeScope {
                outer_reference: Some(self.shared.clone()),
                ..scope
            }
        } else if let Some(layers) = self.elided_layers.get(&parameter.binding) {
            LifetimeScope {
                outer_reference: Some(OuterReference::Elided { layers: *layers }),
                ..scope
            }
        } else {
            scope
        }
    }
}
