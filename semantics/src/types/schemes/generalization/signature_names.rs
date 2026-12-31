use rustc_hash::FxHashSet;

use super::mentioned_generics::MentionedGenerics;
use crate::types::component::ComponentTypes;
use crate::types::declarations::GenericRegistry;
use crate::types::schemes::Schemes;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct SignatureNames<'c> {
    schemes: &'c Schemes,
    component: &'c ComponentTypes,
    generics: &'c GenericRegistry,
}

impl<'c> SignatureNames<'c> {
    pub(in crate::types) fn new(
        schemes: &'c Schemes,
        component: &'c ComponentTypes,
        generics: &'c GenericRegistry,
    ) -> Self {
        Self {
            schemes,
            component,
            generics,
        }
    }

    pub(in crate::types) fn of(&self, generic: GenericId) -> FxHashSet<&'c str> {
        let signature = self.signature_of(generic).unwrap_or_else(|| vec![generic]);
        (signature.iter())
            .filter_map(|id| self.generics.param(*id))
            .map(|param| param.name.as_ref())
            .collect()
    }

    pub(in crate::types) fn declare(&self, generic: GenericId) -> bool {
        !self.generics.origins().is_inferred(generic)
    }

    fn signature_of(&self, generic: GenericId) -> Option<Vec<GenericId>> {
        let scheme = (self.schemes.settled())
            .map(|(_, scheme)| scheme)
            .find(|scheme| scheme.params.iter().any(|param| param.id == generic));
        match scheme {
            Some(scheme) => Some(scheme.params.iter().map(|param| param.id).collect()),
            None => (self.component.bodies())
                .map(|body| self.generics_in(body))
                .find(|found| found.contains(&generic)),
        }
    }

    fn generics_in(&self, body: &Type) -> Vec<GenericId> {
        let mut reached = MentionedGenerics::default();
        for generic in MentionedGenerics::of(body).into_ids() {
            reached.reach(generic, &|id| {
                (self.generics.param(id).into_iter()).flat_map(|param| &param.bounds)
            });
        }
        reached.into_ids()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::SignatureNames;
    use crate::core::{BindingId, ClosureKind};
    use crate::types::component::ComponentTypes;
    use crate::types::declarations::GenericRegistry;
    use crate::types::schemes::Schemes;
    use crate::types::ty::{GenericParam, Scheme, Type};

    struct SignatureNamesFixture {
        schemes: Schemes,
        component: ComponentTypes,
        generics: GenericRegistry,
    }

    impl SignatureNamesFixture {
        const SETTLED: BindingId = BindingId::from_index(0);
        const OPEN: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            Self {
                schemes: Schemes::default(),
                component: ComponentTypes::default(),
                generics: GenericRegistry::default(),
            }
        }

        fn declare(&mut self, name: &str) -> GenericParam {
            self.generics.declare(name, Vec::new())
        }

        fn settle(&mut self, params: &[&GenericParam]) {
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: params.iter().map(|param| (*param).clone()).collect(),
                body: Type::unit(),
            };
            self.schemes.settle(Self::SETTLED, scheme);
        }

        fn check(&mut self, params: &[&GenericParam]) {
            let parameters = params.iter().map(|param| Type::Generic(param.id)).collect();
            let body = Type::Function(ClosureKind::Fn, parameters, Box::new(Type::unit()));
            self.component.expect(Self::OPEN, body);
        }

        fn names_beside(&self, param: &GenericParam) -> FxHashSet<&str> {
            SignatureNames::new(&self.schemes, &self.component, &self.generics).of(param.id)
        }
    }

    #[test]
    fn a_generic_of_a_settled_scheme_takes_the_names_of_that_scheme() {
        let mut fixture = SignatureNamesFixture::new();
        let (item, key, other) = (
            fixture.declare("item"),
            fixture.declare("key"),
            fixture.declare("other"),
        );
        fixture.settle(&[&item, &key]);
        fixture.check(&[&item, &other]);
        assert_eq!(
            fixture.names_beside(&item),
            FxHashSet::from_iter(["item", "key"])
        );
    }

    #[test]
    fn a_generic_of_a_definition_under_check_takes_the_names_of_its_body() {
        let mut fixture = SignatureNamesFixture::new();
        let (item, key, other) = (
            fixture.declare("item"),
            fixture.declare("key"),
            fixture.declare("other"),
        );
        fixture.settle(&[&other]);
        fixture.check(&[&item, &key]);
        assert_eq!(
            fixture.names_beside(&item),
            FxHashSet::from_iter(["item", "key"])
        );
    }

    #[test]
    fn a_generic_of_no_signature_takes_its_own_name_alone() {
        let mut fixture = SignatureNamesFixture::new();
        let (item, other) = (fixture.declare("item"), fixture.declare("other"));
        fixture.settle(&[&other]);
        fixture.check(&[&other]);
        assert_eq!(fixture.names_beside(&item), FxHashSet::from_iter(["item"]));
    }
}
