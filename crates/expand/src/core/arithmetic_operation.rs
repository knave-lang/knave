use super::arithmetic_operator::ArithmeticOperator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArithmeticOperation {
    pub operator: ArithmeticOperator,
    pub left_argument: usize,
    pub right_argument: usize,
}
