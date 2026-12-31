use super::instantiation::Instantiation;
use super::scheme_environment::SchemeEnvironment;
use super::ty::Type;
use crate::core::{BindingArena, BindingId};

pub(super) struct GlobalTypes<'a> {
    environment: &'a SchemeEnvironment,
    bindings: &'a BindingArena,
    instantiation: Instantiation<'a>,
}

impl<'a> GlobalTypes<'a> {
    pub(super) fn new(
        environment: &'a SchemeEnvironment,
        bindings: &'a BindingArena,
        instantiation: Instantiation<'a>,
    ) -> Self {
        Self {
            environment,
            bindings,
            instantiation,
        }
    }

    pub(super) fn of(&mut self, binding: BindingId) -> Type {
        if let Some(expected) = self.environment.component.expected_if_member(binding) {
            return expected.clone();
        }
        if let Some(open) = self.environment.scheme_before_any_pin(binding) {
            return self.instantiation.instantiate_open(open);
        }
        match self.environment.schemes.scheme(binding) {
            Some(scheme) => self.instantiation.instantiate(scheme),
            None => self.unknown_type(binding),
        }
    }

    fn unknown_type(&mut self, binding: BindingId) -> Type {
        assert!(
            !self.environment.outcomes.is_unreached(binding),
            "the definition graph missed a reference to the prelude's `{}`",
            self.bindings.get(binding).name()
        );
        self.instantiation.fresh()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::GlobalTypes;
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId};
    use crate::types::definition_outcomes::DefinitionOutcomes;
    use crate::types::generic_registry::GenericRegistry;
    use crate::types::instantiation::Instantiation;
    use crate::types::scheme_environment::SchemeEnvironment;
    use crate::types::ty::{Scheme, Type};
    use crate::types::unification::Unifier;

    struct GlobalTypesFixture {
        environment: SchemeEnvironment,
        bindings: BindingArena,
        generics: GenericRegistry,
        unifier: Unifier,
        global: BindingId,
    }

    impl GlobalTypesFixture {
        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let global = bindings.add(BindingInfo::new(
                "global".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            Self {
                environment: SchemeEnvironment::default(),
                bindings,
                generics: GenericRegistry::default(),
                unifier: Unifier::default(),
                global,
            }
        }

        fn settle_generic_scheme(&mut self) {
            let param = self.generics.declare("item", Vec::new());
            let scheme = Scheme {
                lifetimes: Vec::new(),
                body: Type::Generic(param.id),
                params: vec![param],
            };
            self.environment.schemes.settle(self.global, scheme);
        }

        fn global_type(&mut self) -> Type {
            let implied = &self.environment.implied_bounds;
            let instantiation = Instantiation::new(&self.generics, implied, &mut self.unifier);
            GlobalTypes::new(&self.environment, &self.bindings, instantiation).of(self.global)
        }
    }

    #[test]
    fn a_member_of_the_open_component_keeps_its_current_type() {
        let mut fixture = GlobalTypesFixture::new();
        fixture.settle_generic_scheme();
        let component = &mut fixture.environment.component;
        component.expect(fixture.global, Type::unit());
        assert_eq!(fixture.global_type(), Type::unit());
    }

    #[test]
    fn each_reference_to_a_settled_global_gets_its_own_instance() {
        let mut fixture = GlobalTypesFixture::new();
        fixture.settle_generic_scheme();
        let (first, second) = (fixture.global_type(), fixture.global_type());
        assert!(matches!(first, Type::Var(_)));
        assert_ne!(first, second);
    }

    #[test]
    fn a_global_without_a_scheme_gets_a_fresh_type() {
        let mut fixture = GlobalTypesFixture::new();
        assert!(matches!(fixture.global_type(), Type::Var(_)));
    }

    #[test]
    #[should_panic(expected = "the definition graph missed a reference")]
    fn a_reference_to_an_unreached_prelude_definition_panics() {
        let mut fixture = GlobalTypesFixture::new();
        let unreached = Rc::new(FxHashSet::from_iter([fixture.global]));
        fixture.environment.outcomes = DefinitionOutcomes::new(unreached);
        fixture.global_type();
    }
}
