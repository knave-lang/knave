use rustc_hash::FxHashMap;

use crate::types::GenericBinding;
use crate::types::ty::LifetimelessType;
use crate::types::ty::{Bound, GenericId, Lifetime, Scheme, Type};

#[derive(Default)]
pub struct InlineShapes {
    shapes: Vec<Scheme>,
}

impl InlineShapes {
    pub fn add(&mut self, scheme: &Scheme) {
        if !self.shapes.iter().any(|known| Self::same(known, scheme)) {
            self.shapes.push(scheme.clone());
        }
    }

    pub fn same(scheme: &Scheme, other: &Scheme) -> bool {
        SchemeShape::of(scheme).matches(other)
    }

    pub fn instantiated_as(&self, used: &Type) -> Option<&Scheme> {
        let mut instantiated =
            (self.shapes.iter()).filter(|shape| Self::instantiates(&shape.body, used));
        let only = instantiated.next()?;
        instantiated.next().is_none().then_some(only)
    }

    fn instantiates(declared: &Type, used: &Type) -> bool {
        let bound = GenericBinding::of(declared, used).into_bound();
        LifetimelessType(&declared.substitute(&bound)) == LifetimelessType(used)
    }
}

struct SchemeShape<'s> {
    scheme: &'s Scheme,
    renaming: FxHashMap<GenericId, GenericId>,
}

impl<'s> SchemeShape<'s> {
    fn of(scheme: &'s Scheme) -> Self {
        Self {
            scheme,
            renaming: FxHashMap::default(),
        }
    }

    fn matches(mut self, other: &Scheme) -> bool {
        if self.scheme.params.len() != other.params.len() {
            return false;
        }
        self.renaming = self
            .scheme
            .params
            .iter()
            .zip(&other.params)
            .map(|(mine, theirs)| (mine.id, theirs.id))
            .collect();
        let bounds = self
            .scheme
            .params
            .iter()
            .zip(&other.params)
            .all(|(mine, theirs)| {
                mine.bounds.len() == theirs.bounds.len()
                    && mine
                        .bounds
                        .iter()
                        .zip(&theirs.bounds)
                        .all(|(mine, theirs)| self.same_bound(mine, theirs))
            });
        bounds && self.same_type(&self.scheme.body, &other.body)
    }

    fn same_bound(&self, mine: &Bound, theirs: &Bound) -> bool {
        mine.binding == theirs.binding
            && match (&mine.argument, &theirs.argument) {
                (Some(mine), Some(theirs)) => self.same_type(mine, theirs),
                (None, None) => true,
                _ => false,
            }
    }

    fn same_type(&self, mine: &Type, theirs: &Type) -> bool {
        match (mine, theirs) {
            (Type::Generic(mine), Type::Generic(theirs)) => self.renaming.get(mine) == Some(theirs),
            (Type::Named(mine, my_parts), Type::Named(theirs, their_parts)) => {
                mine == theirs && self.same_types(my_parts, their_parts)
            }
            (Type::Function(..), Type::Function(..)) => self.same_function(mine, theirs),
            (Type::Ref(mine, my_referent), Type::Ref(theirs, their_referent))
            | (Type::Mut(mine, my_referent), Type::Mut(theirs, their_referent)) => {
                Self::same_lifetime(mine, theirs) && self.same_type(my_referent, their_referent)
            }
            _ => mine == theirs,
        }
    }

    fn same_function(&self, mine: &Type, theirs: &Type) -> bool {
        let (
            Type::Function(my_kind, my_parameters, my_result),
            Type::Function(their_kind, their_parameters, their_result),
        ) = (mine, theirs)
        else {
            return false;
        };
        my_kind == their_kind
            && self.same_types(my_parameters, their_parameters)
            && self.same_type(my_result, their_result)
    }

    fn same_types(&self, mine: &[Type], theirs: &[Type]) -> bool {
        mine.len() == theirs.len()
            && mine
                .iter()
                .zip(theirs)
                .all(|(mine, theirs)| self.same_type(mine, theirs))
    }

    fn same_lifetime(mine: &Lifetime, theirs: &Lifetime) -> bool {
        matches!(
            (mine, theirs),
            (Lifetime::Elided, Lifetime::Elided) | (Lifetime::Written(_), Lifetime::Written(_))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::InlineShapes;
    use crate::types::ty::{GenericId, GenericParam, Scheme, Type};

    struct Schemes;

    impl Schemes {
        fn identity(generic: usize) -> Scheme {
            let id = GenericId::new(generic);
            Scheme {
                lifetimes: Vec::new(),
                params: vec![GenericParam {
                    id,
                    name: "a".into(),
                    bounds: Vec::new(),
                }],
                body: Type::Function(
                    crate::core::ClosureKind::Fn,
                    vec![Type::Generic(id)],
                    Box::new(Type::Generic(id)),
                ),
            }
        }

        fn shared(generic: usize) -> Scheme {
            let referent = Type::Generic(GenericId::new(generic));
            Scheme {
                body: Type::shared(referent),
                ..Self::identity(generic)
            }
        }

        fn mutable(generic: usize) -> Scheme {
            let referent = Type::Generic(GenericId::new(generic));
            Scheme {
                body: Type::mutable(referent),
                ..Self::identity(generic)
            }
        }

        fn unit_identity() -> Type {
            Type::Function(
                crate::core::ClosureKind::Fn,
                vec![Type::unit()],
                Box::new(Type::unit()),
            )
        }

        fn shapes<const COUNT: usize>(schemes: [Scheme; COUNT]) -> InlineShapes {
            let mut shapes = InlineShapes::default();
            schemes.iter().for_each(|scheme| shapes.add(scheme));
            shapes
        }
    }

    #[test]
    fn a_scheme_with_renamed_generics_keeps_one_shape() {
        let shapes = Schemes::shapes([Schemes::identity(0), Schemes::identity(7)]);
        assert!(shapes.instantiated_as(&Schemes::unit_identity()).is_some());
        assert_eq!(shapes.shapes.len(), 1);
    }

    #[test]
    fn a_reference_keeps_one_shape_only_beside_the_same_reference() {
        let shared = Schemes::shapes([Schemes::shared(0), Schemes::shared(3)]);
        assert_eq!(shared.shapes.len(), 1);
        let writes = Schemes::shapes([Schemes::mutable(3), Schemes::mutable(5)]);
        assert_eq!(writes.shapes.len(), 1);
        let mixed = Schemes::shapes([Schemes::shared(0), Schemes::mutable(3)]);
        assert_eq!(mixed.shapes.len(), 2);
    }

    #[test]
    fn a_use_that_two_shapes_instantiate_has_no_scheme() {
        let mut concrete = Schemes::identity(7);
        concrete.body = Schemes::unit_identity();
        let shapes = Schemes::shapes([Schemes::identity(0), concrete]);
        assert!(shapes.instantiated_as(&Schemes::unit_identity()).is_none());
    }

    #[test]
    fn a_use_takes_the_one_shape_that_it_instantiates() {
        let shapes = Schemes::shapes([Schemes::identity(0), Schemes::shared(3)]);
        let taken = shapes.instantiated_as(&Schemes::unit_identity());
        assert_eq!(
            taken.map(|scheme| &scheme.body),
            Some(&Schemes::identity(0).body)
        );
    }
}
