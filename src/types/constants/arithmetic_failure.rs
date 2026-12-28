#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithmeticFailure {
    Overflow,
    DivisionByZero,
}
