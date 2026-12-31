use super::declared_generic_bounds::DeclaredGenericBounds;
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, GenericId};

pub(in crate::types) struct UnifiedBounds<'a> {
    declared: DeclaredGenericBounds<'a>,
    traits: &'a TraitTable,
}

impl<'a> UnifiedBounds<'a> {
    pub(in crate::types) fn new(
        declared: DeclaredGenericBounds<'a>,
        traits: &'a TraitTable,
    ) -> Self {
        Self { declared, traits }
    }

    pub(in crate::types) fn declared_bound_implies(
        &self,
        generic: GenericId,
        bound: &Bound,
    ) -> bool {
        (self.declared.of(generic))
            .iter()
            .any(|declared| self.traits.implies(declared, bound, generic))
    }
}
