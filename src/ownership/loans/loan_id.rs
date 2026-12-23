#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LoanId {
    index: usize,
    lends_a_temporary: bool,
}

impl LoanId {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            lends_a_temporary: false,
        }
    }

    pub fn of_temporary(index: usize) -> Self {
        Self {
            index,
            lends_a_temporary: true,
        }
    }

    pub fn index(self) -> usize {
        self.index
    }

    pub fn lends_a_temporary(self) -> bool {
        self.lends_a_temporary
    }
}
