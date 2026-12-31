use crate::core::{Literal, PrimitiveType};
use crate::reader::NumberValue;
use crate::types::ty::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiteralKind {
    Integer,
    Float,
    Text,
    Boolean,
}

impl LiteralKind {
    pub fn of(literal: &Literal) -> Self {
        match literal {
            Literal::String(_) => LiteralKind::Text,
            Literal::Bool(_) => LiteralKind::Boolean,
            Literal::Number(number) => match number.value() {
                NumberValue::Integer(_) => LiteralKind::Integer,
                NumberValue::Float(_) => LiteralKind::Float,
            },
        }
    }

    pub fn default_type(self) -> Type {
        match self {
            LiteralKind::Float => Type::Primitive(PrimitiveType::F64),
            LiteralKind::Integer => Type::Primitive(PrimitiveType::I64),
            LiteralKind::Text => Type::str_ref(),
            LiteralKind::Boolean => Type::bool(),
        }
    }

    pub fn default_primitive(self) -> Option<PrimitiveType> {
        match self.default_type() {
            Type::Primitive(primitive) => Some(primitive),
            _ => None,
        }
    }

    pub fn described(self) -> &'static str {
        match self {
            LiteralKind::Integer => "an integer",
            LiteralKind::Float => "a float",
            LiteralKind::Text => "a string",
            LiteralKind::Boolean => "a boolean",
        }
    }

    pub fn defaulting_to(default: PrimitiveType) -> Option<Self> {
        [Self::Integer, Self::Float]
            .into_iter()
            .find(|kind| kind.default_type() == Type::Primitive(default))
    }

    pub fn accepts(self, value: &Type) -> bool {
        match (self, value) {
            (_, Type::Primitive(PrimitiveType::Form)) => true,
            (LiteralKind::Integer, Type::Primitive(primitive)) => {
                primitive.is_integer() || primitive.is_float()
            }
            (LiteralKind::Float, Type::Primitive(primitive)) => primitive.is_float(),
            (LiteralKind::Text | LiteralKind::Boolean, _) => *value == self.default_type(),
            _ => false,
        }
    }

    pub(in crate::types) fn merge(
        left: Option<LiteralKind>,
        right: Option<LiteralKind>,
    ) -> Option<LiteralKind> {
        match (left, right) {
            (Some(left), Some(right)) => left.merge_known(right),
            (left, right) => left.or(right),
        }
    }

    fn merge_known(self, other: LiteralKind) -> Option<LiteralKind> {
        match (self, other) {
            (LiteralKind::Integer, LiteralKind::Float)
            | (LiteralKind::Float, LiteralKind::Integer) => Some(LiteralKind::Float),
            _ => (self == other).then_some(self),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::LiteralKind;
    use crate::core::Literal;
    use crate::reader::{Number, NumberValue};

    #[test]
    fn each_literal_has_its_own_kind() {
        let literals = [
            Literal::Number(Number::new("1", NumberValue::Integer(1))),
            Literal::Number(Number::new("1.5", NumberValue::Float(1.5))),
            Literal::String(Rc::from("text")),
            Literal::Bool(true),
        ];
        assert_eq!(
            literals.map(|literal| LiteralKind::of(&literal)),
            [
                LiteralKind::Integer,
                LiteralKind::Float,
                LiteralKind::Text,
                LiteralKind::Boolean,
            ]
        );
    }
}
