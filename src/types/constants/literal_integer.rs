use crate::core::Literal;
use crate::reader::NumberValue;
use crate::types::typed::TypedLeaf;

impl TypedLeaf {
    pub fn literal_integer(&self) -> Option<i128> {
        match self {
            TypedLeaf::Literal(Literal::Number(number)) => match number.value() {
                NumberValue::Integer(value) => Some(*value),
                NumberValue::Float(_) => None,
            },
            _ => None,
        }
    }
}
