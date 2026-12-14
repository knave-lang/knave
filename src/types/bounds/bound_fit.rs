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

#[cfg(test)]
mod tests {
    use super::BoundFit;
    use crate::core::BindingId;
    use crate::types::traits::TraitTable;
    use crate::types::ty::{Bound, GenericId, Type};
    use crate::types::unifier::Unifier;

    struct BoundFitFixture {
        unifier: Unifier,
        traits: TraitTable,
        bound: Bound,
        generic: GenericId,
    }

    impl BoundFitFixture {
        fn new() -> Self {
            Self {
                unifier: Unifier::default(),
                traits: TraitTable::default(),
                bound: Bound::plain(BindingId::from_index(0)),
                generic: GenericId::new(0),
            }
        }

        fn misses_the_bound_on_a_generic_bounded_by(&mut self, bounds: Vec<Bound>) -> bool {
            self.unifier.register_generic(self.generic, bounds);
            let Type::Var(var) = self.unifier.fresh() else {
                panic!("a fresh type is a variable");
            };
            self.unifier.add_bound(var, self.bound.clone());
            BoundFit::new(&self.unifier, &self.traits)
                .misses_a_bound(var, &Type::Generic(self.generic))
        }
    }

    #[test]
    fn a_generic_that_declares_the_bound_misses_nothing() {
        let mut fixture = BoundFitFixture::new();
        let declared = vec![fixture.bound.clone()];
        assert!(!fixture.misses_the_bound_on_a_generic_bounded_by(declared));
    }

    #[test]
    fn a_generic_without_the_bound_misses_it() {
        let mut fixture = BoundFitFixture::new();
        assert!(fixture.misses_the_bound_on_a_generic_bounded_by(Vec::new()));
    }
}
