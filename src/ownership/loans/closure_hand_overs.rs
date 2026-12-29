use super::value_use::ValueUse;
use crate::core::BindingId;

pub struct ClosureHandOvers {
    pub unreported: Vec<ValueUse>,
    pub copied_locals: Vec<BindingId>,
    pub is_copied_in_place: bool,
    pub is_enclosed: bool,
}
