#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LoanId {
    index: u32,
    lends_a_temporary: bool,
}

impl LoanId {
    pub fn new(index: usize) -> Self {
        Self {
            index: u32::try_from(index).expect("a body has fewer than 2^32 loans"),
            lends_a_temporary: false,
        }
    }

    pub fn of_temporary(index: usize) -> Self {
        Self {
            lends_a_temporary: true,
            ..Self::new(index)
        }
    }

    pub fn index(self) -> usize {
        self.index as usize
    }

    pub fn lends_a_temporary(self) -> bool {
        self.lends_a_temporary
    }
}
