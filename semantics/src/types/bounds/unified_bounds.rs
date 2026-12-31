use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, GenericId};
use crate::types::unification::Unifier;

pub(in crate::types) struct UnifiedBounds<'a> {
    unifier: &'a Unifier,
    traits: &'a TraitTable,
}

impl<'a> UnifiedBounds<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(in crate::types) fn declared_bound_implies(
        &self,
        generic: GenericId,
        bound: &Bound,
    ) -> bool {
        self.unifier
            .generic_bounds(generic)
            .iter()
            .any(|declared| self.traits.implies(declared, bound, generic))
    }
}
