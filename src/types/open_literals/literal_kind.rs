use crate::core::PrimitiveType;
use crate::reader::NumberValue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiteralKind {
    Integer,
    Float,
}

impl LiteralKind {
    pub fn of(number: &NumberValue) -> Self {
        match number {
            NumberValue::Integer(_) => LiteralKind::Integer,
            NumberValue::Float(_) => LiteralKind::Float,
        }
    }

    pub fn default_type(self) -> PrimitiveType {
        match self {
            LiteralKind::Float => PrimitiveType::F64,
            LiteralKind::Integer => PrimitiveType::I64,
        }
    }

    pub fn defaulting_to(default: PrimitiveType) -> Option<Self> {
        [Self::Integer, Self::Float]
            .into_iter()
            .find(|kind| kind.default_type() == default)
    }

    pub fn accepts(self, primitive: PrimitiveType) -> bool {
        match self {
            LiteralKind::Integer => primitive.is_integer() || primitive.is_float(),
            LiteralKind::Float => primitive.is_float(),
        }
    }

    pub(in crate::types) fn merge(
        left: Option<LiteralKind>,
        right: Option<LiteralKind>,
    ) -> Option<LiteralKind> {
        match (left, right) {
            (Some(LiteralKind::Float), _) | (_, Some(LiteralKind::Float)) => {
                Some(LiteralKind::Float)
            }
            (Some(LiteralKind::Integer), _) | (_, Some(LiteralKind::Integer)) => {
                Some(LiteralKind::Integer)
            }
            (None, None) => None,
        }
    }
}
