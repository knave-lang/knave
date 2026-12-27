#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CaptureHolding {
    Borrowed,
    Owned,
    OwnedUnlessCopied,
}
