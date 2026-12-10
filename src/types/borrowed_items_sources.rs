use super::checking_facts::CheckingFacts;
use super::display::TypeDisplay;
use super::rust_types::RustTypeTable;
use super::unifier::Unifier;
use crate::core::BindingArena;

pub(super) struct BorrowedItemsSources<'a> {
    pub(super) checking_facts: &'a CheckingFacts,
    pub(super) bindings: &'a BindingArena,
    pub(super) unifier: &'a Unifier,
    pub(super) rust_types: &'a RustTypeTable,
    pub(super) display: TypeDisplay<'a>,
}
