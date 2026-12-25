use super::borrow_depth::BorrowDepth;
use super::passage::Passage;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct BorrowingArgument {
    pub position: usize,
    pub depth: BorrowDepth,
    pub passage: Passage,
}
