use super::loan_place::LoanPlace;
use crate::core::BindingId;

#[derive(Default)]
pub struct TakenCaptures {
    pub roots: Vec<BindingId>,
    pub places: Vec<LoanPlace>,
    pub changed: Vec<BindingId>,
}
