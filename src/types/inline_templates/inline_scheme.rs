use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::{Bound, GenericId, Lifetime, Scheme, Type};

pub enum InlineScheme {
    One(Rc<Scheme>),
    Several,
}

impl InlineScheme {
    pub fn widened(self, other: &Scheme) -> Self {
        match self {
            Self::One(scheme) if Self::same_shape(&scheme, other) => Self::One(scheme),
            _ => Self::Several,
        }
    }

    pub fn same_shape(scheme: &Scheme, other: &Scheme) -> bool {
        SchemeShape::of(scheme).matches(other)
    }

    pub fn single(&self) -> Option<&Scheme> {
        match self {
            Self::One(scheme) => Some(scheme),
            Self::Several => None,
        }
    }
}

struct SchemeShape<'s> {
    scheme: &'s Scheme,
    renaming: FxHashMap<GenericId, GenericId>,
    lifetimes: FxHashMap<BindingId, BindingId>,
}

impl<'s> SchemeShape<'s> {
    fn of(scheme: &'s Scheme) -> Self {
        Self {
            scheme,
            renaming: FxHashMap::default(),
            lifetimes: FxHashMap::default(),
        }
    }

    fn matches(mut self, other: &Scheme) -> bool {
        if self.scheme.params.len() != other.params.len()
            || self.scheme.lifetimes.len() != other.lifetimes.len()
        {
            return false;
        }
        self.lifetimes = (self.scheme.lifetimes.iter().copied())
            .zip(other.lifetimes.iter().copied())
            .collect();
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
                self.same_lifetime(*mine, *theirs) && self.same_type(my_referent, their_referent)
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

    fn same_lifetime(&self, mine: Lifetime, theirs: Lifetime) -> bool {
        match (mine, theirs) {
            (Lifetime::Elided, Lifetime::Elided) => true,
            (Lifetime::Written(mine), Lifetime::Written(theirs)) => {
                self.lifetimes.get(&mine) == Some(&theirs)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InlineScheme;
    use crate::core::BindingId;
    use crate::types::ty::{GenericId, GenericParam, Lifetime, Scheme, Type};
    use std::rc::Rc;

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
    }

    #[test]
    fn a_scheme_with_renamed_generics_keeps_one_scheme() {
        let widened =
            InlineScheme::One(Rc::new(Schemes::identity(0))).widened(&Schemes::identity(7));
        assert!(widened.single().is_some());
    }

    #[test]
    fn a_reference_keeps_one_scheme_only_beside_the_same_reference() {
        let referring = |generic: usize| {
            let mut scheme = Schemes::identity(generic);
            let id = GenericId::new(generic);
            scheme.body = Type::shared(Type::Generic(id));
            scheme
        };
        let kept = InlineScheme::One(Rc::new(referring(0))).widened(&referring(3));
        assert!(kept.single().is_some());
        let mut changed = referring(3);
        changed.body = Type::mutable(Type::Generic(GenericId::new(3)));
        let mut changed_again = referring(5);
        changed_again.body = Type::mutable(Type::Generic(GenericId::new(5)));
        let writes = InlineScheme::One(Rc::new(changed)).widened(&changed_again);
        assert!(writes.single().is_some());
        let mut shared = referring(3);
        shared.body = Type::mutable(Type::Generic(GenericId::new(3)));
        assert!(kept.widened(&shared).single().is_none());
    }

    #[test]
    fn a_scheme_that_ties_another_lifetime_has_another_shape() {
        let lending = |first: u32, lent: usize| {
            let lifetimes: Vec<_> = (first..first + 2).map(BindingId::from_index).collect();
            let borrowed = |position: usize| {
                Type::Ref(
                    Lifetime::Written(lifetimes[position]),
                    Box::new(Type::unit()),
                )
            };
            let mut scheme = Schemes::identity(0);
            scheme.body = Type::Function(
                crate::core::ClosureKind::Fn,
                vec![borrowed(0), borrowed(1)],
                Box::new(borrowed(lent)),
            );
            scheme.lifetimes = lifetimes;
            scheme
        };
        assert!(InlineScheme::same_shape(&lending(0, 1), &lending(5, 1)));
        assert!(!InlineScheme::same_shape(&lending(0, 1), &lending(5, 0)));
    }

    #[test]
    fn a_scheme_of_another_shape_makes_several() {
        let mut other = Schemes::identity(7);
        other.body = Type::unit();
        let widened = InlineScheme::One(Rc::new(Schemes::identity(0))).widened(&other);
        assert!(widened.single().is_none());
        assert!(
            InlineScheme::Several
                .widened(&Schemes::identity(0))
                .single()
                .is_none()
        );
    }
}
