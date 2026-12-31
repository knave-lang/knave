use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedProgram, TypedTraitMethod};

pub(in crate::types::instantiation) struct DeclaredMethod<'p> {
    trait_binding: BindingId,
    declaration: &'p TypedTraitMethod,
}

impl<'p> DeclaredMethod<'p> {
    pub(in crate::types::instantiation) fn new(
        trait_binding: BindingId,
        declaration: &'p TypedTraitMethod,
    ) -> Self {
        Self {
            trait_binding,
            declaration,
        }
    }

    pub(in crate::types::instantiation) fn trait_binding(&self) -> BindingId {
        self.trait_binding
    }

    pub(in crate::types::instantiation) fn declaration(&self) -> &'p TypedTraitMethod {
        self.declaration
    }

    pub(in crate::types::instantiation) fn bodies(&self, program: &TypedProgram) -> Vec<BindingId> {
        let name = program.bindings.get(self.declaration.binding).name();
        program.trait_method_bodies(self.trait_binding, name)
    }

    pub(in crate::types::instantiation) fn implementor<'t>(
        &self,
        called: &'t Type,
    ) -> Option<&'t Type> {
        let self_place = self.declaration.self_place.as_ref()?;
        Some(self_place.implementor(called)?.innermost_referent())
    }
}
