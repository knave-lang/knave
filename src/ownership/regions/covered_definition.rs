use super::borrowing_closure::BorrowingClosure;
use crate::types::TypedDefinition;

pub(super) struct CoveredDefinition<'e> {
    pub definition: &'e TypedDefinition,
    pub closures: Vec<BorrowingClosure<'e>>,
}
