use super::layer_marks::LayerMarks;
use super::loan_depth::LoanDepth;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemMove {
    pub from: LoanDepth,
    pub to: LoanDepth,
    pub marks: LayerMarks,
}
