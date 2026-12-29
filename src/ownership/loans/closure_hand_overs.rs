use super::repeating_place::RepeatingPlace;
use super::value_use::ValueUse;
use crate::core::BindingId;

pub struct ClosureHandOvers {
    pub unreported: Vec<ValueUse>,
    pub repeated_locals: Vec<BindingId>,
    pub is_copied_in_place: bool,
    pub made_in: Option<RepeatingPlace>,
}
