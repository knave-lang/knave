use super::loan_depth::LoanDepth;
use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbedValue {
    Item,
    Capture(BindingId),
}

#[derive(Clone, Copy)]
pub struct ProbedLayer {
    pub value: ProbedValue,
    pub depth: LoanDepth,
}
