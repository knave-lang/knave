use super::capture::Capture;
use super::capture_holding::CaptureHolding;

pub struct ClosureNode {
    pub function: usize,
    pub captures: Vec<Capture>,
    pub holding: CaptureHolding,
}
