use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::inline_scheme::InlineScheme;
use crate::types::ty::{GenericId, GenericParam, Scheme, Type};

#[derive(Default)]
pub struct SharedSchemes {
    by_outline: FxHashMap<Type, Vec<Rc<Scheme>>>,
}

impl SharedSchemes {
    pub fn share(&mut self, scheme: &Scheme) -> Rc<Scheme> {
        let linking = Self::with_linking_bounds(scheme);
        let alike = (self.by_outline)
            .entry(Self::outline(&linking.body))
            .or_default();
        let known = (alike.iter()).find(|known| InlineScheme::same_shape(known, &linking));
        match known {
            Some(known) => Rc::clone(known),
            None => {
                let shared = Rc::new(linking);
                alike.push(Rc::clone(&shared));
                shared
            }
        }
    }

    fn with_linking_bounds(scheme: &Scheme) -> Scheme {
        let linking = |param: &GenericParam| GenericParam {
            id: param.id,
            name: Rc::clone(&param.name),
            bounds: (param.bounds.iter())
                .filter(|bound| bound.argument.is_some())
                .cloned()
                .collect(),
        };
        Scheme {
            lifetimes: scheme.lifetimes.clone(),
            params: scheme.params.iter().map(linking).collect(),
            body: scheme.body.clone(),
        }
    }

    fn outline(ty: &Type) -> Type {
        match ty {
            Type::Generic(_) => Type::Generic(GenericId::new(0)),
            Type::Ref(_, referent) => Type::shared(Self::outline(referent)),
            Type::Mut(_, referent) => Type::mutable(Self::outline(referent)),
            _ => ty.map_parts(Self::outline),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::SharedSchemes;
    use crate::core::BindingId;
    use crate::types::ty::{Bound, GenericId, GenericParam, Lifetime, Scheme, Type};

    struct SchemeFixture;

    impl SchemeFixture {
        fn of(index: usize, body: impl Fn(Type, Lifetime) -> Type) -> Scheme {
            let generic = GenericId::new(index);
            let lifetime = BindingId::from_index(index as u32);
            Scheme {
                lifetimes: vec![lifetime],
                params: vec![GenericParam {
                    id: generic,
                    name: "a".into(),
                    bounds: Vec::new(),
                }],
                body: body(Type::Generic(generic), Lifetime::Written(lifetime)),
            }
        }

        fn are_shared(first: &Scheme, second: &Scheme) -> bool {
            let mut schemes = SharedSchemes::default();
            Rc::ptr_eq(&schemes.share(first), &schemes.share(second))
        }
    }

    #[test]
    fn schemes_that_differ_only_in_their_names_are_one_scheme() {
        let bodies: [fn(Type, Lifetime) -> Type; 3] = [
            |generic, _| generic,
            |generic, lifetime| Type::Ref(lifetime, Box::new(generic)),
            |generic, lifetime| Type::Mut(lifetime, Box::new(generic)),
        ];
        for body in bodies {
            let (first, second) = (SchemeFixture::of(1, body), SchemeFixture::of(2, body));
            assert!(
                SchemeFixture::are_shared(&first, &second),
                "{:?}",
                first.body
            );
        }
    }

    #[test]
    fn schemes_with_one_outline_and_two_shapes_stay_apart() {
        let written = SchemeFixture::of(1, |generic, lifetime| {
            Type::Ref(lifetime, Box::new(generic))
        });
        let elided = SchemeFixture::of(2, |generic, _| Type::shared(generic));
        assert!(!SchemeFixture::are_shared(&written, &elided));
    }

    #[test]
    fn only_a_bound_that_names_another_type_tells_two_schemes_apart() {
        let bounded = |bound: Option<Bound>| {
            let mut scheme = SchemeFixture::of(1, |generic, _| generic);
            scheme.params[0].bounds.extend(bound);
            scheme
        };
        let binding = BindingId::from_index(9);
        let plain = bounded(Some(Bound::plain(binding)));
        let linking = bounded(Some(Bound::with_argument(binding, Type::unit())));
        assert!(SchemeFixture::are_shared(&bounded(None), &plain));
        assert!(!SchemeFixture::are_shared(&bounded(None), &linking));
    }
}
