#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionTie {
    Lent,
    LentOutermost,
    Held,
    HeldBeneath,
    HeldThroughCallbacks,
}
