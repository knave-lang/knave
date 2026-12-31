use super::arithmetic_operation::ArithmeticOperation;
use super::arithmetic_operator::ArithmeticOperator;
use super::expression_operators::{BinaryOperator, UnaryOperator};
use super::expression_tree::TemplateExpression;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorShape {
    LogicalNot,
    Negation,
    Arithmetic(ArithmeticOperation),
}

impl OperatorShape {
    pub(super) fn of(expression: &TemplateExpression) -> Option<Self> {
        match expression {
            TemplateExpression::Unary(UnaryOperator::Not, value) => {
                Self::placeholder(value).map(|_| Self::LogicalNot)
            }
            TemplateExpression::Unary(UnaryOperator::Negate, value) => {
                Self::placeholder(value).map(|_| Self::Negation)
            }
            TemplateExpression::Binary(operator, left, right) => Self::arithmetic(
                *operator,
                Self::placeholder(left)?,
                Self::placeholder(right)?,
            ),
            _ => None,
        }
    }

    fn placeholder(expression: &TemplateExpression) -> Option<usize> {
        match expression {
            TemplateExpression::Placeholder(index) => Some(*index),
            _ => None,
        }
    }

    fn arithmetic(operator: BinaryOperator, left: usize, right: usize) -> Option<Self> {
        ArithmeticOperator::of_binary(operator).map(|operator| {
            Self::Arithmetic(ArithmeticOperation {
                operator,
                left_argument: left,
                right_argument: right,
            })
        })
    }
}
