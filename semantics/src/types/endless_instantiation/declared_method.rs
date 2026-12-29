use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;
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

    pub(super) fn implementor<'t>(&self, called: &'t Type) -> Option<&'t Type> {
        let self_place = self.declaration.self_place.as_ref()?;
        Some(self_place.implementor(called)?.innermost_referent())
    }
}
