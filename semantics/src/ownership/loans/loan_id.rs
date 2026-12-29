#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LoanId {
    Lent(usize),
    Captured(usize),
    Temporary(usize),
}
