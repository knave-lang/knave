use crate::core::BindingId;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedProgram};
use crate::types::typed_trait_method::TypedTraitMethod;

pub(super) struct DeclaredMethod<'p> {
    trait_binding: BindingId,
    declaration: &'p TypedTraitMethod,
}

impl<'p> DeclaredMethod<'p> {
    pub(super) fn new(trait_binding: BindingId, declaration: &'p TypedTraitMethod) -> Self {
        Self {
            trait_binding,
            declaration,
        }
    }

    pub(super) fn trait_binding(&self) -> BindingId {
        self.trait_binding
    }

    pub(super) fn declaration(&self) -> &'p TypedTraitMethod {
        self.declaration
    }

    pub(super) fn bodies(&self, program: &TypedProgram) -> Vec<BindingId> {
        let name = program.bindings.get(self.declaration.binding).name();
        program.trait_method_bodies(self.trait_binding, name)
    }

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
