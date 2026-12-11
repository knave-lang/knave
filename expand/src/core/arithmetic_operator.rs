use std::ops::RangeInclusive;

use super::expression_operators::BinaryOperator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithmeticOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl ArithmeticOperator {
    pub fn of(symbol: char) -> Option<Self> {
        match symbol {
            '+' => Some(Self::Add),
            '-' => Some(Self::Subtract),
            '*' => Some(Self::Multiply),
            '/' => Some(Self::Divide),
            '%' => Some(Self::Remainder),
            _ => None,
        }
    }

    pub(super) fn of_binary(operator: BinaryOperator) -> Option<Self> {
        match operator {
            BinaryOperator::Add => Some(Self::Add),
            BinaryOperator::Subtract => Some(Self::Subtract),
            BinaryOperator::Multiply => Some(Self::Multiply),
            BinaryOperator::Divide => Some(Self::Divide),
            BinaryOperator::Remainder => Some(Self::Remainder),
            _ => None,
        }
    }

    pub fn apply_within(
        self,
        left: i128,
        right: i128,
        range: &RangeInclusive<i128>,
    ) -> Option<i128> {
        let quotient_fits = !self.divides() || range.contains(&left.checked_div(right)?);
        self.apply(left, right)
            .filter(|value| quotient_fits && range.contains(value))
    }

    pub fn divides(self) -> bool {
        matches!(self, Self::Divide | Self::Remainder)
    }

    fn apply(self, left: i128, right: i128) -> Option<i128> {
        match self {
            Self::Add => left.checked_add(right),
            Self::Subtract => left.checked_sub(right),
            Self::Multiply => left.checked_mul(right),
            Self::Divide => left.checked_div(right),
            Self::Remainder => left.checked_rem(right),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArithmeticOperator;
    use crate::core::expression_operators::BinaryOperator;
    use std::ops::RangeInclusive;

    struct ArithmeticFixture;

    impl ArithmeticFixture {
        const SIGNED_BYTE: RangeInclusive<i128> = -128..=127;

        fn apply(symbol: char, left: i128, right: i128) -> Option<i128> {
            ArithmeticOperator::of(symbol)
                .expect("an arithmetic symbol")
                .apply_within(left, right, &Self::SIGNED_BYTE)
        }
    }

    #[test]
    fn computes_within_the_range() {
        assert_eq!(ArithmeticFixture::apply('+', 1, 2), Some(3));
        assert_eq!(ArithmeticFixture::apply('-', 1, 1), Some(0));
        assert_eq!(ArithmeticFixture::apply('*', -4, 3), Some(-12));
        assert_eq!(ArithmeticFixture::apply('/', -7, 2), Some(-3));
        assert_eq!(ArithmeticFixture::apply('%', -7, 2), Some(-1));
    }

    #[test]
    fn knows_no_value_where_rust_overflows() {
        assert_eq!(ArithmeticFixture::apply('+', 127, 1), None);
        assert_eq!(ArithmeticFixture::apply('*', 64, 2), None);
        assert_eq!(ArithmeticFixture::apply('/', -128, -1), None);
        assert_eq!(ArithmeticFixture::apply('%', -128, -1), None);
    }

    #[test]
    fn knows_no_value_of_a_division_by_zero() {
        assert_eq!(ArithmeticFixture::apply('/', 7, 0), None);
        assert_eq!(ArithmeticFixture::apply('%', 7, 0), None);
    }

    #[test]
    fn reads_no_operator_from_another_symbol() {
        assert_eq!(ArithmeticOperator::of('<'), None);
    }

    #[test]
    fn reads_each_arithmetic_binary_operator() {
        for (operator, arithmetic) in [
            (BinaryOperator::Add, Some(ArithmeticOperator::Add)),
            (BinaryOperator::Subtract, Some(ArithmeticOperator::Subtract)),
            (BinaryOperator::Multiply, Some(ArithmeticOperator::Multiply)),
            (BinaryOperator::Divide, Some(ArithmeticOperator::Divide)),
            (
                BinaryOperator::Remainder,
                Some(ArithmeticOperator::Remainder),
            ),
            (BinaryOperator::Less, None),
        ] {
            assert_eq!(ArithmeticOperator::of_binary(operator), arithmetic);
        }
    }
}
