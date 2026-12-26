use super::rust_prelude_methods::RustPreludeMethods;
use crate::core::BindingId;
use crate::types::{Borrow, RustDefinedTypes, Type, TypedArgument, TypedProgram};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReceiverSpelling {
    Method,
    TraitArgument,
    ObjectInBox { prefix: &'static str },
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

    pub(super) fn element(&self, argument: &TypedArgument) -> ReceiverSpelling {
        let element = argument.value.ty.innermost_referent();
        let types = self.program.declarations.types();
        if types.boxed_object(element).is_some() && !self.is_implemented_for(element) {
            return ReceiverSpelling::ObjectInBox {
                prefix: Self::object_prefix(argument.borrow),
            };
        }
        if self.rust_may_have_the_method(element) {
            ReceiverSpelling::TraitArgument
        } else {
            ReceiverSpelling::Method
        }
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

    fn object_prefix(borrow: Borrow) -> &'static str {
        match borrow {
            Borrow::Deref(_) | Borrow::Collapse(1) => "&**",
            _ => "&*",
        }
    }
}
