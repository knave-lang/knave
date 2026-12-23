use super::slice_place::SlicePlace;
use crate::types::{RustTypeTable, Type, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct SliceTypes<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> SliceTypes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            rust_types: program.declarations.types().rust_types(),
        }
    }

    pub(super) fn borrowed<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        match ty {
            Type::Ref(_, inner) if self.is_slice(inner) => Some(inner),
            _ => None,
        }
    }

    pub(super) fn all_borrowed<'t>(&self, ty: &'t Type) -> Vec<&'t Type> {
        let parts = ty.parts().into_iter();
        self.borrowed(ty)
            .into_iter()
            .chain(parts.flat_map(|part| self.all_borrowed(part)))
            .collect()
    }

    fn is_slice(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.rust_types.is_slice(*binding))
    }

    pub(super) fn place_of(&self, declared: &Type) -> SlicePlace {
        if declared.is_concrete() {
            SlicePlace::Expected
        } else if self.borrowed(declared).is_some() {
            SlicePlace::Read
        } else {
            SlicePlace::Inferred
        }
    }
}
