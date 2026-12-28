use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use crate::core::BindingId;

#[derive(Default)]
pub struct TakenCaptures {
    pub roots: Vec<BindingId>,
    pub places: Vec<LoanPlace>,
    pub copied: Vec<PlaceAccess>,
    pub changed: Vec<BindingId>,
    pub opaque: Vec<BindingId>,
}

impl TakenCaptures {
    pub fn changes_or_holds_an_opaque_value(&self) -> bool {
        !self.changed.is_empty() || !self.opaque.is_empty()
    }
}
