use std::ops::RangeInclusive;

use super::ArithmeticFailure;
use crate::core::{ArithmeticOperator, PrimitiveType, WideInteger};
use crate::types::literal_primitives::LiteralPrimitives;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

#[derive(Clone, Copy)]
pub struct IntegerType {
    primitive: PrimitiveType,
    minimum: WideInteger,
    maximum: WideInteger,
}

impl IntegerType {
    pub fn in_program(program: &TypedProgram, ty: &Type) -> Option<Self> {
        LiteralPrimitives::new(program)
            .primitive(ty)
            .and_then(Self::of)
    }

    fn of(primitive: PrimitiveType) -> Option<Self> {
        let (minimum, maximum) = primitive.integer_range()?.into_inner();
        Some(Self {
            primitive,
            minimum,
            maximum,
        })
    }

    pub fn range(&self) -> RangeInclusive<WideInteger> {
        self.minimum..=self.maximum
    }

    pub fn is_unsigned(&self) -> bool {
        self.minimum == WideInteger::ZERO
    }

    pub(super) fn shown_range(&self) -> String {
        format!("from {} to {}", self.minimum, self.maximum)
    }

    pub(super) fn shown(&self) -> &'static str {
        self.primitive.names().shown()
    }

    pub fn negate(&self, value: WideInteger) -> Result<WideInteger, ArithmeticFailure> {
        self.compute(ArithmeticOperator::Subtract, WideInteger::ZERO, value)
    }

    pub(super) fn compute(
        &self,
        operator: ArithmeticOperator,
        left: WideInteger,
        right: WideInteger,
    ) -> Result<WideInteger, ArithmeticFailure> {
        if operator.divides() && right == WideInteger::ZERO {
            return Err(ArithmeticFailure::DivisionByZero);
        }
        operator
            .apply_within(left, right, &self.range())
            .ok_or(ArithmeticFailure::Overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::IntegerType;
    use crate::core::{ArithmeticOperator, PrimitiveType, WideInteger};
    use crate::types::constants::ArithmeticFailure;

    struct TypeFixture {
        ty: IntegerType,
    }

    impl TypeFixture {
        fn of(primitive: PrimitiveType) -> Self {
            Self {
                ty: IntegerType::of(primitive).expect("an integer type"),
            }
        }

        fn compute(
            &self,
            operator: ArithmeticOperator,
            [left, right]: [i128; 2],
        ) -> Result<WideInteger, ArithmeticFailure> {
            self.ty.compute(operator, left.into(), right.into())
        }

        fn compute_with_the_largest(
            &self,
            operator: ArithmeticOperator,
            right: u128,
        ) -> Result<WideInteger, ArithmeticFailure> {
            self.ty.compute(operator, u128::MAX.into(), right.into())
        }

        fn negate(&self, value: i128) -> Result<WideInteger, ArithmeticFailure> {
            self.ty.negate(value.into())
        }
    }

    #[test]
    fn computes_a_result_that_fits() {
        let byte = TypeFixture::of(PrimitiveType::U8);
        assert_eq!(
            byte.compute(ArithmeticOperator::Add, [200, 55]),
            Ok(255_u128.into())
        );
        assert_eq!(
            TypeFixture::of(PrimitiveType::I8).negate(127),
            Ok((-127_i128).into())
        );
    }

    #[test]
    fn a_zero_operand_fails_only_a_division() {
        assert_eq!(
            TypeFixture::of(PrimitiveType::I64).compute(ArithmeticOperator::Add, [7, 0]),
            Ok(7_u128.into())
        );
    }

    #[test]
    fn overflows_past_either_end() {
        let byte = TypeFixture::of(PrimitiveType::U8);
        for (operator, operands) in [
            (ArithmeticOperator::Add, [200, 56]),
            (ArithmeticOperator::Subtract, [0, 1]),
        ] {
            assert_eq!(
                byte.compute(operator, operands),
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
                int.compute(operator, [7, 0]),
                Err(ArithmeticFailure::DivisionByZero)
            );
        }
    }

    #[test]
    fn computes_up_to_the_largest_unsigned_integer() {
        let widest = TypeFixture::of(PrimitiveType::U128);
        for (operator, right, result) in [
            (ArithmeticOperator::Add, 0, u128::MAX),
            (ArithmeticOperator::Subtract, u128::MAX, 0),
            (ArithmeticOperator::Multiply, 1, u128::MAX),
            (ArithmeticOperator::Divide, 2, u128::MAX / 2),
            (ArithmeticOperator::Remainder, 2, 1),
        ] {
            assert_eq!(
                widest.compute_with_the_largest(operator, right),
                Ok(result.into()),
                "{operator:?}"
            );
        }
    }

    #[test]
    fn fails_past_the_largest_unsigned_integer() {
        let widest = TypeFixture::of(PrimitiveType::U128);
        for (operator, right, failure) in [
            (ArithmeticOperator::Add, 1, ArithmeticFailure::Overflow),
            (ArithmeticOperator::Multiply, 2, ArithmeticFailure::Overflow),
            (
                ArithmeticOperator::Divide,
                0,
                ArithmeticFailure::DivisionByZero,
            ),
            (
                ArithmeticOperator::Remainder,
                0,
                ArithmeticFailure::DivisionByZero,
            ),
        ] {
            assert_eq!(
                widest.compute_with_the_largest(operator, right),
                Err(failure),
                "{operator:?}"
            );
        }
        assert_eq!(
            widest.compute(ArithmeticOperator::Subtract, [0, 1]),
            Err(ArithmeticFailure::Overflow)
        );
        assert_eq!(
            widest.ty.negate(u128::MAX.into()),
            Err(ArithmeticFailure::Overflow)
        );
    }

    #[test]
    fn the_largest_signed_type_overflows_past_its_end() {
        let widest = TypeFixture::of(PrimitiveType::I128);
        assert_eq!(
            widest.compute(ArithmeticOperator::Add, [i128::MAX, 1]),
            Err(ArithmeticFailure::Overflow)
        );
    }

    #[test]
    fn shows_the_whole_range() {
        assert_eq!(
            TypeFixture::of(PrimitiveType::U128).ty.shown_range(),
            format!("from 0 to {}", u128::MAX)
        );
    }
}
