use super::loan_place::LoanPlace;
use crate::core::BindingId;

#[derive(Default)]
pub struct TakenCaptures {
    pub roots: Vec<BindingId>,
    pub places: Vec<LoanPlace>,
    pub changed: Vec<BindingId>,
    pub opaque: Vec<BindingId>,
}

impl TakenCaptures {
    pub fn changes_or_holds_an_opaque_value(&self) -> bool {
        !self.changed.is_empty() || !self.opaque.is_empty()
    }
}
