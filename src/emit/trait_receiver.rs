use super::rust_prelude_methods::RustPreludeMethods;
use super::trait_method::TraitMethod;
use super::trait_scope::TraitScope;
use crate::types::{RustDefinedTypes, Type, TypedProgram};

#[derive(Clone, Copy)]
pub(super) enum PathReceiver {
    Implementor,
    BoxedObject,
}

pub(super) struct TraitReceiver<'p> {
    program: &'p TypedProgram,
    method: &'p TraitMethod<'p>,
    scope: TraitScope<'p>,
}

impl<'p> TraitReceiver<'p> {
    pub(super) fn new(
        program: &'p TypedProgram,
        method: &'p TraitMethod<'p>,
        scope: TraitScope<'p>,
    ) -> Self {
        Self {
            program,
            method,
            scope,
        }
    }

    pub(super) fn in_path_call(&self, implementor: &Type) -> Option<PathReceiver> {
        if self.is_reached_through_a_box(implementor) {
            Some(PathReceiver::BoxedObject)
        } else if self.another_method_may_run(implementor) {
            Some(PathReceiver::Implementor)
        } else {
            None
        }
    }

    fn is_reached_through_a_box(&self, element: &Type) -> bool {
        let types = self.program.declarations.types();
        types.boxed_object(element).is_some() && !self.is_implemented_for(element)
    }

    fn another_method_may_run(&self, implementor: &Type) -> bool {
        matches!(implementor, Type::Generic(_)) || self.must_name_its_trait(implementor)
    }

    pub(super) fn must_name_its_trait(&self, implementor: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        RustDefinedTypes::new(rust_types).include(implementor)
            || self.shares_its_name_with_a_known_method()
    }

    fn shares_its_name_with_a_known_method(&self) -> bool {
        let rust_name = self.method.rust_name();
        RustPreludeMethods::include(rust_name)
            || (self.scope)
                .has_the_method_in_another_trait(rust_name, self.method.info().trait_binding)
    }

    fn is_implemented_for(&self, element: &Type) -> bool {
        let mut implementations = self.program.declarations.traits().impls().iter();
        implementations.any(|implementation| {
            implementation.trait_binding == self.method.info().trait_binding
                && implementation.implementor == *element
        })
    }
}
