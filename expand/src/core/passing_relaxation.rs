#[derive(Clone, Copy)]
pub enum PassingRelaxation {
    Operand,
    OperandSharedReference,
    SharedReference,
    Exact,
}
