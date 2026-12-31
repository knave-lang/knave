use super::indexed_element::IndexedElement;
use crate::emit::rust_prelude_methods::RustPreludeMethods;
use crate::emit::trait_method::TraitMethod;
use crate::emit::trait_scope::TraitScope;
use crate::types::{RustDefinedTypes, Type, TypedProgram};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ReceiverSpelling {
    Method,
    TraitArgument { prefix: String },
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

    pub(super) fn spelling_on(&self, element: &IndexedElement) -> ReceiverSpelling {
        let innermost = element.beneath_references();
        if self.is_reached_through_a_box(innermost) {
            ReceiverSpelling::TraitArgument {
                prefix: element.borrow_of_boxed_object(),
            }
        } else if self.another_method_may_run(innermost) {
            ReceiverSpelling::TraitArgument {
                prefix: element.borrow_beneath_references(),
            }
        } else {
            ReceiverSpelling::Method
        }
    }

    fn is_reached_through_a_box(&self, element: &Type) -> bool {
        let types = self.program.declarations.types();
        types.boxed_object(element).is_some() && !self.is_implemented_for(element)
    }

    fn another_method_may_run(&self, element: &Type) -> bool {
        let written_name = self.method.written_name();
        let rust_types = self.program.declarations.types().rust_types();
        matches!(element, Type::Generic(_))
            || RustDefinedTypes::new(rust_types).include(element)
            || RustPreludeMethods::include(written_name)
            || (self.scope)
                .has_the_method_in_another_trait(written_name, self.method.info().trait_binding)
    }

    fn is_implemented_for(&self, element: &Type) -> bool {
        let mut implementations = self.program.declarations.traits().impls().iter();
        implementations.any(|implementation| {
            implementation.trait_binding == self.method.info().trait_binding
                && implementation.implementor == *element
        })
    }
}
