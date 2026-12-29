use crate::core::{Literal, PrimitiveType};
use crate::reader::{Number, NumberValue};
use crate::run::value::Value;
use crate::types::{Type, Unborrowed};

pub struct LinkedLiteral;

impl LinkedLiteral {
    const DIGIT_SEPARATOR: &'static str = "_";

    pub fn value(literal: &Literal, ty: &Type) -> Option<Value> {
        match literal {
            Literal::Bool(value) => Some(Value::Bool(*value)),
            Literal::String(text) => Some(Value::Text(text.clone())),
            Literal::Number(number) => match Unborrowed::of(ty) {
                Type::Primitive(primitive) => Self::number(number, *primitive),
                _ => None,
            },
        }
    }

    fn number(number: &Number, primitive: PrimitiveType) -> Option<Value> {
        match (primitive, number.value()) {
            (PrimitiveType::U128, _) => None,
            (PrimitiveType::F32, _) => Self::digits(number).parse().ok().map(Value::Single),
            (PrimitiveType::F64, _) => Self::digits(number).parse().ok().map(Value::Double),
            (_, NumberValue::Integer(value)) => Some(Value::Integer(*value, primitive)),
            (_, NumberValue::Float(_)) => None,
        }
    }

    fn digits(number: &Number) -> String {
        number.text().replace(Self::DIGIT_SEPARATOR, "")
    }
}

#[cfg(test)]
mod tests {
    use super::LinkedLiteral;
    use crate::core::{Literal, PrimitiveType};
    use crate::reader::{Number, NumberValue};
    use crate::run::value::Value;
    use crate::types::Type;

    struct NumberFixture;

    impl NumberFixture {
        fn value(text: &str, value: NumberValue, primitive: PrimitiveType) -> Option<Value> {
            let literal = Literal::Number(Number::new(text, value));
            LinkedLiteral::value(&literal, &Type::shared(Type::Primitive(primitive)))
        }
    }

    #[test]
    fn a_number_takes_the_type_of_its_place() {
        let one = || NumberValue::Integer(1);
        let small = NumberFixture::value("1", one(), PrimitiveType::U8);
        let single = NumberFixture::value("1", one(), PrimitiveType::F32);
        let double = NumberFixture::value("1_0.5", NumberValue::Float(10.5), PrimitiveType::F64);
        assert!(matches!(small, Some(Value::Integer(1, PrimitiveType::U8))));
        assert!(matches!(single, Some(Value::Single(1.0))));
        assert!(matches!(double, Some(Value::Double(10.5))));
    }

    #[test]
    fn a_number_that_no_value_holds_is_refused() {
        let half = NumberValue::Float(0.5);
        assert!(NumberFixture::value("1", NumberValue::Integer(1), PrimitiveType::U128).is_none());
        assert!(NumberFixture::value("0.5", half.clone(), PrimitiveType::I64).is_none());
        let open = Literal::Number(Number::new("0.5", half));
        assert!(LinkedLiteral::value(&open, &Type::Var(crate::types::TypeVar::new(0))).is_none());
    }
}
