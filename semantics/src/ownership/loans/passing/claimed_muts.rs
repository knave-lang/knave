#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ClaimedMuts {
    None,
    Written,
    Every,
}
