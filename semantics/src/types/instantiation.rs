use rustc_hash::FxHashMap;

use super::bounds::ImpliedBounds;
use super::generic_registry::GenericRegistry;
use super::pinning::OpenScheme;
use super::ty::{GenericId, Scheme, Type};
use super::unifier::{LiteralKind, Unifier};

pub(super) struct Instantiation<'a> {
    generics: &'a GenericRegistry,
    implied: &'a ImpliedBounds,
    unifier: &'a mut Unifier,
}

impl<'a> Instantiation<'a> {
    pub(super) fn new(
        generics: &'a GenericRegistry,
        implied: &'a ImpliedBounds,
        unifier: &'a mut Unifier,
    ) -> Self {
        Self {
            generics,
            implied,
            unifier,
        }
    }

    pub(super) fn instantiate(&mut self, scheme: &Scheme) -> Type {
        let fresh: Vec<Type> = (scheme.params.iter())
            .map(|param| self.fresh_instance(self.generics.origins().literal(param.id)))
            .collect();
        self.instance_of(scheme, &fresh, self.implied)
    }

    pub(super) fn instantiate_open(&mut self, open: &OpenScheme) -> Type {
        let scheme = open.scheme();
        let fresh: Vec<Type> = (scheme.params.iter())
            .map(|param| self.fresh_instance(open.literal(param.id)))
            .collect();
        self.instance_of(scheme, &fresh, &ImpliedBounds::default())
    }

    fn instance_of(&mut self, scheme: &Scheme, fresh: &[Type], implied: &ImpliedBounds) -> Type {
        let replacements: FxHashMap<GenericId, Type> = scheme
            .params
            .iter()
            .zip(fresh)
            .map(|(param, value)| (param.id, value.clone()))
            .collect();
        for (param, value) in scheme.params.iter().zip(fresh) {
            if let Type::Var(var) = value {
                let bounds = param.bounds.iter().chain(implied.of(param.id));
                for bound in bounds {
                    self.unifier
                        .variables()
                        .state_mut(*var)
                        .bounds
                        .add(bound.substituted(&replacements));
                }
            }
        }
        if scheme.lifetimes.is_empty() {
            scheme.body.substitute(&replacements)
        } else {
            scheme
                .body
                .without_written_lifetimes()
                .substitute(&replacements)
        }
    }

    pub(super) fn fresh(&mut self) -> Type {
        self.unifier.variables().fresh()
    }

    fn fresh_instance(&mut self, literal: Option<LiteralKind>) -> Type {
        match literal {
            Some(literal) => self.unifier.variables().fresh_literal(literal),
            None => self.unifier.variables().fresh(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instantiation;
    use crate::core::BindingId;
    use crate::types::bounds::ImpliedBounds;
    use crate::types::generic_registry::GenericRegistry;
    use crate::types::ty::{Bound, GenericParam, Scheme, Type, TypeVar};
    use crate::types::unifier::{LiteralKind, Unifier};

    struct InstantiationFixture {
        registry: GenericRegistry,
        implied: ImpliedBounds,
        unifier: Unifier,
        param: GenericParam,
    }

    impl InstantiationFixture {
        const DISPLAY: BindingId = BindingId::from_index(0);
        const DEBUG: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            let mut registry = GenericRegistry::default();
            let param = registry.declare("a", vec![Bound::plain(Self::DISPLAY)]);
            Self {
                registry,
                implied: ImpliedBounds::default(),
                unifier: Unifier::default(),
                param,
            }
        }

        fn instance(&mut self) -> TypeVar {
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: vec![self.param.clone()],
                body: Type::Generic(self.param.id),
            };
            let instance = Instantiation::new(&self.registry, &self.implied, &mut self.unifier)
                .instantiate(&scheme);
            let Type::Var(var) = instance else {
                unreachable!("the scheme's body is its generic")
            };
            var
        }
    }

    #[test]
    fn an_instance_carries_the_declared_bounds_of_its_generic() {
        let mut fixture = InstantiationFixture::new();
        let var = fixture.instance();
        assert_eq!(
            fixture.unifier.substitution().bounds(var),
            [Bound::plain(InstantiationFixture::DISPLAY)]
        );
    }

    #[test]
    fn an_instance_carries_the_implied_bounds_of_its_generic() {
        let mut fixture = InstantiationFixture::new();
        fixture
            .implied
            .record(fixture.param.id, Bound::plain(InstantiationFixture::DEBUG));
        let var = fixture.instance();
        assert!(
            fixture
                .unifier
                .substitution()
                .bounds(var)
                .contains(&Bound::plain(InstantiationFixture::DEBUG))
        );
    }

    #[test]
    fn a_literal_generic_instantiates_as_a_literal_variable() {
        let mut fixture = InstantiationFixture::new();
        fixture
            .registry
            .origins_mut()
            .mark_literal(fixture.param.id, LiteralKind::Integer);
        let var = fixture.instance();
        assert_eq!(
            fixture.unifier.substitution().literal_kind(var),
            Some(LiteralKind::Integer)
        );
    }

    #[test]
    fn a_plain_generic_instantiates_as_a_plain_variable() {
        let mut fixture = InstantiationFixture::new();
        let var = fixture.instance();
        assert_eq!(fixture.unifier.substitution().literal_kind(var), None);
    }

    #[test]
    fn each_instance_gets_a_fresh_variable() {
        let mut fixture = InstantiationFixture::new();
        assert_ne!(fixture.instance(), fixture.instance());
    }
}
