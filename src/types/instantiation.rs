use rustc_hash::FxHashMap;

use super::bounds::ImpliedBounds;
use super::generic_registry::GenericRegistry;
use super::open_literals::LiteralKind;
use super::open_literals::OpenScheme;
use super::ty::{Bound, GenericId, Scheme, Type};
use super::unifier::Unifier;

pub(super) struct Instantiation<'a> {
    generics: &'a mut GenericRegistry,
    implied: &'a ImpliedBounds,
    unifier: &'a mut Unifier,
}

impl<'a> Instantiation<'a> {
    pub(super) fn new(
        generics: &'a mut GenericRegistry,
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
        let replacements = (scheme.params.iter())
            .map(|param| {
                let literals = self.generics.literals_mut();
                (param.id, literals.instantiate(param.id, self.unifier))
            })
            .collect();
        let instance = self.instance(scheme, &replacements);
        for param in &scheme.params {
            self.add_bounds(param.id, self.implied.of(param.id), &replacements);
        }
        instance
    }

    pub(super) fn instantiate_open(&mut self, open: &OpenScheme) -> Type {
        let scheme = open.with_numbers(|| self.unifier.fresh_literal(LiteralKind::Integer));
        let replacements = (open.params().iter())
            .map(|param| match open.literal_kind(param.id) {
                Some(kind) => (param.id, self.unifier.fresh_literal(kind)),
                None => (param.id, self.unifier.fresh()),
            })
            .collect();
        self.instance(&scheme, &replacements)
    }

    fn instance(&mut self, scheme: &Scheme, replacements: &FxHashMap<GenericId, Type>) -> Type {
        for param in &scheme.params {
            self.add_bounds(param.id, &param.bounds, replacements);
        }
        if scheme.lifetimes.is_empty() {
            scheme.body.substitute(replacements)
        } else {
            (scheme.body.without_written_lifetimes()).substitute(replacements)
        }
    }

    fn add_bounds<'b>(
        &mut self,
        generic: GenericId,
        bounds: impl IntoIterator<Item = &'b Bound>,
        replacements: &FxHashMap<GenericId, Type>,
    ) {
        if let Type::Var(var) = &replacements[&generic] {
            for bound in bounds {
                self.unifier
                    .add_bound(*var, bound.substituted(replacements));
            }
        }
    }

    pub(super) fn fresh(&mut self) -> Type {
        self.unifier.fresh()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::Instantiation;
    use crate::core::BindingId;
    use crate::types::bounds::ImpliedBounds;
    use crate::types::generic_registry::GenericRegistry;
    use crate::types::open_literals::LiteralKind;
    use crate::types::open_literals::OpenScheme;
    use crate::types::ty::{Bound, GenericId, GenericParam, Scheme, Type, TypeVar};
    use crate::types::unifier::Unifier;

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

        fn scheme(&self) -> Scheme {
            Scheme {
                lifetimes: Vec::new(),
                params: vec![self.param.clone()],
                body: Type::Generic(self.param.id),
            }
        }

        fn instance(&mut self) -> TypeVar {
            let scheme = self.scheme();
            Self::variable(self.instantiation().instantiate(&scheme))
        }

        fn open_instance(&mut self, literals: FxHashMap<GenericId, LiteralKind>) -> TypeVar {
            let open = OpenScheme::written(self.scheme(), literals);
            Self::variable(self.instantiation().instantiate_open(&open))
        }

        fn instantiation(&mut self) -> Instantiation<'_> {
            Instantiation::new(&mut self.registry, &self.implied, &mut self.unifier)
        }

        fn variable(instance: Type) -> TypeVar {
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
            fixture.unifier.bounds(var),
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
                .bounds(var)
                .contains(&Bound::plain(InstantiationFixture::DEBUG))
        );
    }

    #[test]
    fn a_literal_generic_instantiates_as_a_literal_variable() {
        let mut fixture = InstantiationFixture::new();
        fixture
            .registry
            .literals_mut()
            .mark(fixture.param.id, LiteralKind::Integer);
        let var = fixture.instance();
        assert_eq!(
            fixture.unifier.literal_kind(var),
            Some(LiteralKind::Integer)
        );
    }

    #[test]
    fn an_open_scheme_drops_the_bounds_of_its_literal() {
        let kinds = FxHashMap::from_iter([(GenericId::new(0), LiteralKind::Float)]);
        let mut fixture = InstantiationFixture::new();
        let var = fixture.open_instance(kinds);
        assert_eq!(fixture.unifier.literal_kind(var), Some(LiteralKind::Float));
        assert!(fixture.unifier.bounds(var).is_empty());
    }

    #[test]
    fn an_open_scheme_keeps_the_bounds_of_a_plain_generic() {
        let mut fixture = InstantiationFixture::new();
        let var = fixture.open_instance(FxHashMap::default());
        assert_eq!(fixture.unifier.literal_kind(var), None);
        assert_eq!(
            fixture.unifier.bounds(var),
            [Bound::plain(InstantiationFixture::DISPLAY)]
        );
    }

    #[test]
    fn a_plain_generic_instantiates_as_a_plain_variable() {
        let mut fixture = InstantiationFixture::new();
        let var = fixture.instance();
        assert_eq!(fixture.unifier.literal_kind(var), None);
    }

    #[test]
    fn each_instance_gets_a_fresh_variable() {
        let mut fixture = InstantiationFixture::new();
        assert_ne!(fixture.instance(), fixture.instance());
    }
}
