#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorOperand {
    Argument(usize),
    Receiver(usize),
    Builtin,
    Other,
}
