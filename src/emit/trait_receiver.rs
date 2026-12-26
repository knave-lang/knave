use knave_expand::mangle::NameMangler;

use super::indexed_element::IndexedElement;
use super::rust_prelude_methods::RustPreludeMethods;
use super::trait_scope::TraitScope;
use crate::core::BindingId;
use crate::types::{RustDefinedTypes, TraitMethodInfo, Type, TypedProgram};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ReceiverSpelling {
    Method,
    TraitArgument { prefix: String },
}

pub(super) struct TraitReceiver<'p> {
    program: &'p TypedProgram,
    method: &'p TraitMethodInfo,
    rust_name: String,
    scope: TraitScope<'p>,
}

impl<'p> TraitReceiver<'p> {
    pub(super) fn of(program: &'p TypedProgram, method: BindingId, scope: TraitScope<'p>) -> Self {
        let methods = program.declarations.traits().methods();
        Self {
            program,
            method: (methods.get(&method)).expect("a trait receiver belongs to a trait method"),
            rust_name: NameMangler::value(program.bindings.get(method).name()),
            scope,
        }
    }

    pub(super) fn element(&self, element: &IndexedElement) -> ReceiverSpelling {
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
        let rust_types = self.program.declarations.types().rust_types();
        matches!(element, Type::Generic(_))
            || RustDefinedTypes::new(rust_types).include(element)
            || RustPreludeMethods::include(&self.rust_name)
            || (self.scope)
                .has_the_method_in_another_trait(&self.rust_name, self.method.trait_binding)
    }

    fn is_implemented_for(&self, element: &Type) -> bool {
        let mut implementations = self.program.declarations.traits().impls().iter();
        implementations.any(|implementation| {
            implementation.trait_binding == self.method.trait_binding
                && implementation.implementor == *element
        })
    }
}
