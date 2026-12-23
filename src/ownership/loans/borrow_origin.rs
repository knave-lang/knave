use super::held_value::HeldValue;
use super::loan_depth::LoanDepth;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowOrigin {
    Lent(BindingId, LoanDepth),
    Held(HeldValue),
}
