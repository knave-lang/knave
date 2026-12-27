use super::loan_depth::LoanDepth;
use super::probed_value::ProbedValue;

#[derive(Clone, Copy)]
pub struct ProbedLayer {
    pub value: ProbedValue,
    pub depth: LoanDepth,
}
