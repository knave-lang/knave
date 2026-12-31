use crate::core::BindingArena;
use crate::types::rust_types::RustTypeTable;
use crate::types::signatures::WrittenParameters;
use crate::types::ty::TypeDisplay;
use crate::types::unification::Unifier;

pub(in crate::types) struct BorrowedItemsSources<'a> {
    pub(in crate::types) written_parameters: &'a WrittenParameters,
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) unifier: &'a Unifier,
    pub(in crate::types) rust_types: &'a RustTypeTable,
    pub(in crate::types) display: TypeDisplay<'a>,
}
