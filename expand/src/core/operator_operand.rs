#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorOperand {
    Argument(usize),
    Builtin,
    Other,
}
