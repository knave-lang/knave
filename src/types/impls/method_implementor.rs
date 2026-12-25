use crate::core::BindingId;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::{Scheme, Type};

pub(in crate::types) struct MethodImplementor<'s> {
    scheme: &'s Scheme,
    trait_binding: BindingId,
}

impl<'s> MethodImplementor<'s> {
    pub(in crate::types) fn new(scheme: &'s Scheme, trait_binding: BindingId) -> Self {
        Self {
            scheme,
            trait_binding,
        }
    }

    pub(in crate::types) fn at(&self, called: &Type) -> Option<Type> {
        let mut params = self.scheme.params.iter();
        let implementor = params.find(|param| {
            let mut bounds = param.bounds.iter();
            bounds.any(|bound| bound.binding == self.trait_binding)
        })?;
        let filled = SchemeBindings::new(self.scheme).of_parameter(called, implementor.id)?;
        Some(filled.innermost_referent().clone())
    }
}
