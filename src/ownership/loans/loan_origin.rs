#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum LoanOrigin {
    #[default]
    WrittenBorrow,
    Capture,
    OwnedCapture,
}

impl LoanOrigin {
    pub fn is_captured(self) -> bool {
        self != Self::WrittenBorrow
    }

    pub fn is_owned_by_the_closure(self) -> bool {
        self == Self::OwnedCapture
    }
}
