use super::display::TypeDisplay;
use super::rust_types::RustTypeTable;
use super::unifier::Unifier;
use super::written_parameters::WrittenParameters;
use crate::core::BindingArena;

pub(super) struct BorrowedItemsSources<'a> {
    pub(super) written_parameters: &'a WrittenParameters,
    pub(super) bindings: &'a BindingArena,
    pub(super) unifier: &'a Unifier,
    pub(super) rust_types: &'a RustTypeTable,
    pub(super) display: TypeDisplay<'a>,
}
