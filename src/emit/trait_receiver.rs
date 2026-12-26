use super::indexed_element::IndexedElement;
use super::rust_prelude_methods::RustPreludeMethods;
use crate::core::BindingId;
use crate::types::{RustDefinedTypes, Type, TypedProgram};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ReceiverSpelling {
    Method,
    TraitArgument { prefix: String },
}

pub(super) struct TraitReceiver<'p> {
    program: &'p TypedProgram,
    trait_binding: BindingId,
    rust_name: &'p str,
}

impl<'p> TraitReceiver<'p> {
    pub(super) fn of(
        program: &'p TypedProgram,
        trait_binding: BindingId,
        rust_name: &'p str,
    ) -> Self {
        Self {
            program,
            trait_binding,
            rust_name,
        }
    }

    pub(super) fn element(&self, element: &IndexedElement) -> ReceiverSpelling {
        let innermost = element.beneath_references();
        if self.is_reached_through_a_box(innermost) {
            ReceiverSpelling::TraitArgument {
                prefix: element.borrow_of_boxed_object(),
            }
        } else if self.rust_may_have_the_method(innermost) {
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

    fn rust_may_have_the_method(&self, element: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(element, Type::Generic(_))
            || RustDefinedTypes::new(rust_types).include(element)
            || RustPreludeMethods::include(self.rust_name)
    }

    fn is_implemented_for(&self, element: &Type) -> bool {
        let mut implementations = self.program.declarations.traits().impls().iter();
        implementations.any(|implementation| {
            implementation.trait_binding == self.trait_binding
                && implementation.implementor == *element
        })
    }
}
