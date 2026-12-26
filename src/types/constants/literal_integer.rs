use crate::core::{Literal, WideInteger};
use crate::reader::NumberValue;
use crate::types::typed::TypedLeaf;

impl TypedLeaf {
    pub fn literal_integer(&self) -> Option<WideInteger> {
        match self {
            TypedLeaf::Literal(Literal::Number(number)) => match number.value() {
                NumberValue::Integer(value) => Some((*value).into()),
                NumberValue::Float(_) => None,
            },
            _ => None,
        }
    }
}
