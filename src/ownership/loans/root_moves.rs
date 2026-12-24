use super::part_moves::PartMoves;
use crate::core::BindingId;

pub trait RootMoves {
    fn of_a_loan_on(&self, root: BindingId) -> PartMoves;

    fn of_a_value(&self, root: BindingId) -> PartMoves;
}
