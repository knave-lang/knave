#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoanOrigin {
    WrittenBorrow,
    Capture,
}
