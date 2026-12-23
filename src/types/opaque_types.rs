use super::rust_types::RustTypeTable;
use super::ty::Type;

#[derive(Clone, Copy)]
pub struct OpaqueTypes<'t> {
    rust_types: &'t RustTypeTable,
}

impl<'t> OpaqueTypes<'t> {
    pub fn new(rust_types: &'t RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub fn appear_in(&self, ty: &Type) -> bool {
        self.is_opaque(ty) || ty.parts().into_iter().any(|part| self.appear_in(part))
    }

    pub fn is_opaque(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.rust_types.is_opaque(*binding))
    }
}
