#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LoanId(usize);

impl LoanId {
    const FIRST_CAPTURED: usize = usize::MAX / 2;

    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn captured(index: usize) -> Self {
        Self(Self::FIRST_CAPTURED + index)
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn captured_index(self) -> Option<usize> {
        self.0.checked_sub(Self::FIRST_CAPTURED)
    }
}
