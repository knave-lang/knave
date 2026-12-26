use std::ops::RangeInclusive;

use super::ArithmeticFailure;
use super::ConstantInteger;
use crate::core::{ArithmeticOperator, PrimitiveType};

#[derive(Clone, Copy)]
pub struct IntegerType {
    primitive: PrimitiveType,
    minimum: i128,
    maximum: i128,
}

impl IntegerType {
    const ZERO: i128 = 0;

    pub fn of(primitive: PrimitiveType) -> Option<Self> {
        let (minimum, maximum) = primitive.integer_range()?;
        Some(Self {
            primitive,
            minimum,
            maximum,
        })
    }

    pub fn range(&self) -> RangeInclusive<i128> {
        self.minimum..=self.maximum
    }

    pub fn is_unsigned(&self) -> bool {
        self.minimum == Self::ZERO
    }

    pub(super) fn shown_range(&self) -> String {
        let largest = match self.primitive {
            PrimitiveType::U128 => u128::MAX.to_string(),
            _ => self.maximum.to_string(),
        };
        format!("from {} to {largest}", self.minimum)
    }

    pub(super) fn shown(&self) -> &'static str {
        self.primitive.names().shown()
    }

    pub(super) fn negate(&self, value: i128) -> Result<ConstantInteger, ArithmeticFailure> {
        self.compute(ArithmeticOperator::Subtract, Self::ZERO, value)
    }

    pub(super) fn compute(
        &self,
        operator: ArithmeticOperator,
        left: i128,
        right: i128,
    ) -> Result<ConstantInteger, ArithmeticFailure> {
        if operator.divides() && right == Self::ZERO {
            return Err(ArithmeticFailure::DivisionByZero);
        }
        match operator.apply_within(left, right, &self.range()) {
            Some(value) => Ok(ConstantInteger::Known(value)),
            None if self.may_hold_a_larger_result_of(operator) => Ok(ConstantInteger::Unknown),
            None => Err(ArithmeticFailure::Overflow),
        }
    }

    fn may_hold_a_larger_result_of(&self, operator: ArithmeticOperator) -> bool {
        self.primitive == PrimitiveType::U128
            && matches!(
                operator,
                ArithmeticOperator::Add | ArithmeticOperator::Multiply
            )
    }
}

#[cfg(test)]
mod tests {
    use super::IntegerType;
    use crate::core::{ArithmeticOperator, PrimitiveType};
    use crate::types::constants::ArithmeticFailure;
    use crate::types::constants::ConstantInteger;

    struct TypeFixture;

    impl TypeFixture {
        fn of(primitive: PrimitiveType) -> IntegerType {
            IntegerType::of(primitive).expect("an integer type")
        }
    }

    #[test]
    fn computes_a_result_that_fits() {
        let byte = TypeFixture::of(PrimitiveType::U8);
        assert_eq!(
            byte.compute(ArithmeticOperator::Add, 200, 55),
            Ok(ConstantInteger::Known(255))
        );
        assert_eq!(
            TypeFixture::of(PrimitiveType::I8).negate(127),
            Ok(ConstantInteger::Known(-127))
        );
    }

    #[test]
    fn a_zero_operand_fails_only_a_division() {
        assert_eq!(
            TypeFixture::of(PrimitiveType::I64).compute(ArithmeticOperator::Add, 7, 0),
            Ok(ConstantInteger::Known(7))
        );
    }

    #[test]
    fn overflows_past_either_end() {
        let byte = TypeFixture::of(PrimitiveType::U8);
        for (operator, left, right) in [
            (ArithmeticOperator::Add, 200, 56),
            (ArithmeticOperator::Subtract, 0, 1),
        ] {
            assert_eq!(
                byte.compute(operator, left, right),
                Err(ArithmeticFailure::Overflow)
            );
        }
        assert_eq!(
            TypeFixture::of(PrimitiveType::I8).negate(-128),
            Err(ArithmeticFailure::Overflow)
        );
    }

    #[test]
    fn a_division_by_zero_is_no_overflow() {
        let int = TypeFixture::of(PrimitiveType::I64);
        for operator in [ArithmeticOperator::Divide, ArithmeticOperator::Remainder] {
            assert_eq!(
                int.compute(operator, 7, 0),
                Err(ArithmeticFailure::DivisionByZero)
            );
        }
    }

    #[test]
    fn the_largest_unsigned_type_holds_more_than_the_compiler_counts() {
        let widest = TypeFixture::of(PrimitiveType::U128);
        for (operator, left, right) in [
            (ArithmeticOperator::Add, i128::MAX, 1),
            (ArithmeticOperator::Multiply, i128::MAX, 2),
        ] {
            assert_eq!(
                widest.compute(operator, left, right),
                Ok(ConstantInteger::Unknown)
            );
        }
        assert_eq!(
            widest.compute(ArithmeticOperator::Subtract, 0, 1),
            Err(ArithmeticFailure::Overflow)
        );
    }

    #[test]
    fn the_largest_signed_type_overflows_past_what_the_compiler_counts() {
        let widest = TypeFixture::of(PrimitiveType::I128);
        assert_eq!(
            widest.compute(ArithmeticOperator::Add, i128::MAX, 1),
            Err(ArithmeticFailure::Overflow)
        );
    }
}
