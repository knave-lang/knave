use crate::types::bounds::DeclaredGenericBounds;
use crate::types::obligations::Selection;
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::Unifier;

pub(in crate::types) struct BoundFit<'a> {
    unifier: &'a Unifier,
    traits: &'a TraitTable,
    declared: DeclaredGenericBounds<'a>,
}

impl<'a> BoundFit<'a> {
    pub(in crate::types) fn new(
        unifier: &'a Unifier,
        traits: &'a TraitTable,
        declared: DeclaredGenericBounds<'a>,
    ) -> Self {
        Self {
            unifier,
            traits,
            declared,
        }
    }

    pub(in crate::types) fn misses_a_bound(&self, var: TypeVar, value: &Type) -> bool {
        self.unifier
            .substitution()
            .bounds(var)
            .iter()
            .any(|bound| !self.traits.satisfies(bound, value, &self.declared))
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
            .substitution()
            .bounds(var)
            .iter()
            .all(|bound| self.selects_bound(bound, value))
    }

    fn selects_bound(&self, bound: &Bound, value: &Type) -> bool {
        match value {
            Type::Generic(generic) => self.declared.of(*generic).contains(bound),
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
    use crate::types::bounds::DeclaredGenericBounds;
    use crate::types::generic_registry::GenericRegistry;
    use crate::types::traits::TraitTable;
    use crate::types::ty::{Bound, Type};
    use crate::types::unifier::Unifier;

    struct BoundFitFixture {
        unifier: Unifier,
        traits: TraitTable,
        bound: Bound,
        generics: GenericRegistry,
    }

    impl BoundFitFixture {
        fn new() -> Self {
            Self {
                unifier: Unifier::default(),
                traits: TraitTable::default(),
                bound: Bound::plain(BindingId::from_index(0)),
                generics: GenericRegistry::default(),
            }
        }

        fn misses_the_bound_on_a_generic_bounded_by(&mut self, bounds: Vec<Bound>) -> bool {
            let generic = self.generics.declare("a", bounds).id;
            let Type::Var(var) = self.unifier.variables().fresh() else {
                panic!("a fresh type is a variable");
            };
            self.unifier
                .variables()
                .state_mut(var)
                .bounds
                .add(self.bound.clone());
            let declared = DeclaredGenericBounds::new(self.generics.params());
            BoundFit::new(&self.unifier, &self.traits, declared)
                .misses_a_bound(var, &Type::Generic(generic))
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
