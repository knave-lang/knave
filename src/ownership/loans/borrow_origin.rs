use super::held_value::HeldValue;
use crate::core::BindingId;
use crate::ownership::loan_slots::Slot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorrowOrigin {
    Lent(BindingId, Slot),
    Held(HeldValue),
}
