use super::native_call::NativeCall;
use crate::core::PrimitiveType;
use crate::run::panic::Panic;
use crate::run::value::Value;

pub struct Arithmetic {
    verb: &'static str,
    integer: fn(i128, i128) -> Option<i128>,
    single: fn(f32, f32) -> f32,
    double: fn(f64, f64) -> f64,
}

impl Arithmetic {
    const ADDITION: Self = Self {
        verb: "add",
        integer: i128::checked_add,
        single: |left, right| left + right,
        double: |left, right| left + right,
    };
    const SUBTRACTION: Self = Self {
        verb: "subtract",
        integer: i128::checked_sub,
        single: |left, right| left - right,
        double: |left, right| left - right,
    };

    pub fn add(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        Self::ADDITION.of(&call.arguments)
    }

    pub fn sub(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        Self::SUBTRACTION.of(&call.arguments)
    }

    fn of(&self, operands: &[Value]) -> Result<Value, Panic> {
        match operands {
            [Value::Integer(left, primitive), Value::Integer(right, _)] => {
                (self.integer)(*left, *right)
                    .filter(|exact| Self::fits(*exact, *primitive))
                    .map(|exact| Value::Integer(exact, *primitive))
                    .ok_or_else(|| self.overflow())
            }
            [Value::Single(left), Value::Single(right)] => {
                Ok(Value::Single((self.single)(*left, *right)))
            }
            [Value::Double(left), Value::Double(right)] => {
                Ok(Value::Double((self.double)(*left, *right)))
            }
            _ => unreachable!("linking gives arithmetic two operands of one number type"),
        }
    }

    fn fits(exact: i128, primitive: PrimitiveType) -> bool {
        (primitive.integer_range())
            .is_some_and(|(minimum, maximum)| (minimum..=maximum).contains(&exact))
    }

    fn overflow(&self) -> Panic {
        Panic::new(format!("attempt to {} with overflow", self.verb))
    }
}

#[cfg(test)]
mod tests {
    use super::Arithmetic;
    use crate::core::PrimitiveType;
    use crate::run::value::Value;

    struct ArithmeticFixture;

    impl ArithmeticFixture {
        fn small(value: i128) -> Value {
            Value::Integer(value, PrimitiveType::U8)
        }

        fn message(operation: &Arithmetic, operands: [Value; 2]) -> Option<String> {
            (operation.of(&operands).err()).map(|panic| panic.message().to_string())
        }
    }

    #[test]
    fn integers_panic_outside_the_range_of_their_type() {
        let small = ArithmeticFixture::small;
        assert_eq!(
            ArithmeticFixture::message(&Arithmetic::ADDITION, [small(255), small(1)]).as_deref(),
            Some("attempt to add with overflow")
        );
        assert_eq!(
            ArithmeticFixture::message(&Arithmetic::SUBTRACTION, [small(0), small(1)]).as_deref(),
            Some("attempt to subtract with overflow")
        );
        assert_eq!(
            ArithmeticFixture::message(&Arithmetic::ADDITION, [small(254), small(1)]),
            None
        );
    }

    #[test]
    fn integers_that_overflow_the_widest_type_panic() {
        let widest = |value| Value::Integer(value, PrimitiveType::I128);
        let operands = [widest(i128::MAX), widest(1)];
        assert!(ArithmeticFixture::message(&Arithmetic::ADDITION, operands).is_some());
    }

    #[test]
    fn each_float_type_rounds_as_itself() {
        let single = Arithmetic::ADDITION.of(&[Value::Single(0.1), Value::Single(0.2)]);
        let double = Arithmetic::SUBTRACTION.of(&[Value::Double(0.3), Value::Double(0.1)]);
        assert!(matches!(single, Ok(Value::Single(sum)) if sum == 0.1_f32 + 0.2_f32));
        assert!(matches!(double, Ok(Value::Double(rest)) if rest == 0.3_f64 - 0.1_f64));
    }
}
