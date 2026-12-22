use crate::core::BindingId;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::Type;
use crate::types::typed::TypedDefinition;
use crate::types::typed_trait_method::TypedTraitMethod;

pub(super) struct DeclaredMethod<'p> {
    pub(super) trait_binding: BindingId,
    pub(super) declaration: &'p TypedTraitMethod,
}

impl DeclaredMethod<'_> {
    pub(super) fn implementor(&self, method: &TypedDefinition, called: &Type) -> Option<Type> {
        let mut params = method.scheme.params.iter();
        let implementor = params.find(|param| {
            let mut bounds = param.bounds.iter();
            bounds.any(|bound| bound.binding == self.trait_binding)
        })?;
        let filled = SchemeBindings::new(method).of_parameter(called, implementor.id)?;
        Some(filled.innermost_referent().clone())
    }
}
