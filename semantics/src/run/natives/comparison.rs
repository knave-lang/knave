use std::cmp::Ordering;

use super::native_call::NativeCall;
use crate::run::panic::Panic;
use crate::run::value::Value;

pub struct Comparison;

impl Comparison {
    pub fn lt(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        let ordering = Self::ordering(&call.arguments);
        Ok(Value::Bool(ordering.is_some_and(Ordering::is_lt)))
    }

    fn ordering(operands: &[Value]) -> Option<Ordering> {
        match operands {
            [Value::Integer(left, _), Value::Integer(right, _)] => left.partial_cmp(right),
            [Value::Single(left), Value::Single(right)] => left.partial_cmp(right),
            [Value::Double(left), Value::Double(right)] => left.partial_cmp(right),
            _ => unreachable!("linking gives a comparison two operands of one number type"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::Comparison;
    use crate::core::PrimitiveType;
    use crate::run::value::Value;

    #[test]
    fn numbers_of_one_type_compare_and_nan_does_not() {
        let integer = |value| Value::Integer(value, PrimitiveType::I64);
        let less = Some(Ordering::Less);
        assert_eq!(Comparison::ordering(&[integer(-1), integer(2)]), less);
        assert_eq!(
            Comparison::ordering(&[Value::Single(1.0), Value::Single(2.0)]),
            less
        );
        assert_eq!(
            Comparison::ordering(&[Value::Double(1.0), Value::Double(2.0)]),
            less
        );
        assert_eq!(
            Comparison::ordering(&[Value::Double(f64::NAN), Value::Double(2.0)]),
            None
        );
    }
}
