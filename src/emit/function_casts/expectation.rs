#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Expectation {
    Cast,
    Pointer,
    Fixed,
}
