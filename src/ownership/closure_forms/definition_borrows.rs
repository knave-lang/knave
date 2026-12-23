use rustc_hash::FxHashSet;

use super::borrow_sources::BorrowSources;
use super::call_borrows::CallBorrows;
use super::reference_layers::ReferenceLayers;
use crate::core::BindingId;
use crate::ownership::promoted_constants::PromotedConstants;

pub(super) struct DefinitionBorrows<'e> {
    pub sources: BorrowSources<'e>,
    pub calls: &'e CallBorrows<'e>,
    pub layers: ReferenceLayers<'e>,
    pub constants: PromotedConstants<'e>,
    pub shares_a_lifetime: bool,
    pub long_lived: FxHashSet<BindingId>,
}
