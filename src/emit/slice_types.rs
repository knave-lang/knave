use super::slice_place::SlicePlace;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct SliceTypes<'a> {
    program: &'a TypedProgram,
}

impl<'a> SliceTypes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn borrowed<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        match ty {
            Type::Ref(_, inner) if self.is_slice(inner) => Some(inner),
            _ => None,
        }
    }

    fn is_slice(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.program.declarations.types().rust_types().is_slice(*binding))
    }

    pub(super) fn is_fixed_by_any_value(&self, ty: &Type) -> bool {
        match ty {
            Type::Generic(_) => true,
            Type::Primitive(primitive) => !primitive.is_integer() && !primitive.is_float(),
            Type::Named(binding, arguments) => {
                !self.is_opaque(*binding)
                    && arguments
                        .iter()
                        .all(|argument| self.is_fixed_by_any_value(argument))
            }
            _ => false,
        }
    }

    pub(super) fn borrows_a_viewed_value(&self, ty: &Type) -> bool {
        self.is_a_viewed_borrow(ty)
            || ty
                .parts()
                .into_iter()
                .any(|part| self.borrows_a_viewed_value(part))
    }

    fn is_a_viewed_borrow(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        match ty {
            Type::Ref(_, referent) => match referent.as_ref() {
                Type::Primitive(PrimitiveType::String) => true,
                Type::Named(binding, _) => rust_types.is_vector(*binding),
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) fn holds_no_borrow(&self, ty: &Type) -> bool {
        match ty {
            Type::Primitive(_) => true,
            Type::Named(binding, arguments) => {
                (self.is_owning_container(*binding) || self.is_owning_definition(*binding, ty))
                    && arguments
                        .iter()
                        .all(|argument| self.holds_no_borrow(argument))
            }
            _ => false,
        }
    }

    fn is_owning_definition(&self, binding: BindingId, ty: &Type) -> bool {
        let types = self.program.declarations.types();
        let is_defined =
            types.structs().get(binding).is_some() || types.enums().get(binding).is_some();
        is_defined && !self.program.type_holds_borrow(ty)
    }

    fn is_owning_container(&self, binding: BindingId) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        rust_types.is_vector(binding) || rust_types.is_box(binding)
    }

    pub(super) fn is_nameable(&self, ty: &Type) -> bool {
        let is_unnameable = match ty {
            Type::Var(_) | Type::Function(..) | Type::TraitObject(_) => true,
            Type::Named(binding, _) => self.is_opaque(*binding),
            _ => false,
        };
        !is_unnameable && ty.parts().into_iter().all(|part| self.is_nameable(part))
    }

    pub(super) fn place_of(&self, declared: &Type) -> SlicePlace {
        match (self.borrowed(declared), declared.is_concrete()) {
            (Some(_), true) => SlicePlace::Expected,
            (Some(_), false) => SlicePlace::Read,
            (None, true) if self.is_written_name(declared) => SlicePlace::Expected,
            (None, _) => SlicePlace::Inferred,
        }
    }

    fn is_written_name(&self, declared: &Type) -> bool {
        matches!(declared, Type::Named(binding, _) if !self.is_opaque(*binding))
    }

    fn is_opaque(&self, binding: BindingId) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        rust_types.is_opaque(binding)
    }
}
