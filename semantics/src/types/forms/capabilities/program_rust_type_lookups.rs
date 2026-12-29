use crate::types::ty::Type;

pub(in crate::types) trait ProgramRustTypeLookups {
    fn holds_a_rust_type_of_the_program(&self, ty: &Type) -> bool;
}
