use super::passage::Passage;

pub(super) struct BorrowingArgument {
    pub position: usize,
    pub depth: usize,
    pub passage: Passage,
}
