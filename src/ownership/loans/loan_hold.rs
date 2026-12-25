#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoanHold {
    Outright,
    Capture,
    ResultCapture,
}
