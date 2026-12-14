use crate::types::obligations::Selection;
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::Unifier;

pub(in crate::types) struct BoundFit<'a> {
    unifier: &'a Unifier,
    traits: &'a TraitTable,
}

impl<'a> BoundFit<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(in crate::types) fn misses_a_bound(&self, var: TypeVar, value: &Type) -> bool {
        self.unifier.bounds(var).iter().any(|bound| {
            !self
                .traits
                .satisfies(bound, value, &|candidate, required| match candidate {
                    Type::Generic(generic) => {
                        Some(self.unifier.generic_bounds(*generic).contains(required))
                    }
                    _ => None,
                })
        })
    }

    pub(in crate::types) fn passes_through(
        &self,
        var: TypeVar,
        reference: &Type,
        referent: &Type,
    ) -> bool {
        self.misses_a_bound(var, reference) && self.selects_every_bound(var, referent)
    }

    fn selects_every_bound(&self, var: TypeVar, value: &Type) -> bool {
        self.unifier
            .bounds(var)
            .iter()
            .all(|bound| self.selects_bound(bound, value))
    }

    fn selects_bound(&self, bound: &Bound, value: &Type) -> bool {
        match value {
            Type::Generic(generic) => self.unifier.generic_bounds(*generic).contains(bound),
            _ => matches!(
                self.traits.rows(bound.binding).select(bound, value),
                Selection::Implemented { .. }
            ),
        }
    }
}
