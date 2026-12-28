use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use crate::core::BindingId;

#[derive(Default)]
pub struct TakenCaptures {
    pub roots: Vec<BindingId>,
    pub places: Vec<LoanPlace>,
    pub copied: Vec<PlaceAccess>,
    pub changed: Vec<BindingId>,
    pub possibly_copied: Vec<BindingId>,
}

impl TakenCaptures {
    pub fn changes_or_takes_a_possible_copy(&self) -> bool {
        !self.changed.is_empty() || !self.possibly_copied.is_empty()
    }
}
