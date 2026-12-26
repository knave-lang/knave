use rustc_hash::FxHashSet;

use super::borrow_layers::BorrowLayers;
use super::call_borrows::CallBorrows;
use super::local_sources::LocalSources;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::ReturnedValues;

pub(super) struct DefinitionBorrows<'e> {
    pub sources: LocalSources<'e>,
    pub calls: &'e CallBorrows<'e>,
    pub values: ReturnedValues<'e>,
    pub aliases: &'e LetAliases<'e>,
    pub layers: BorrowLayers<'e>,
    pub constants: PromotedConstants<'e>,
    pub shares_a_lifetime: bool,
    pub long_lived: FxHashSet<BindingId>,
}
