use crate::core::{Literal, PrimitiveType};
use crate::reader::{Number, NumberValue};
use crate::types::{Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct RustFallback;

impl RustFallback {
    const INTEGER: PrimitiveType = TypedBinder::RUST_INTEGER_FALLBACK;
    const FLOAT: PrimitiveType = PrimitiveType::F64;

    pub(super) fn gives_the_type_of(literal: &TypedExpr) -> bool {
        match (&literal.kind, &literal.ty) {
            (
                TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))),
                Type::Primitive(_),
            ) => Self::gives(number, &literal.ty),
            _ => true,
        }
    }

    pub(super) fn gives(number: &Number, ty: &Type) -> bool {
        matches!(ty, Type::Primitive(primitive) if *primitive == Self::of(number, *primitive))
    }

    pub(super) fn is_never_suffixed(primitive: PrimitiveType) -> bool {
        let is_a_number = primitive.is_integer() || primitive.is_float();
        !is_a_number || primitive == Self::INTEGER || primitive == Self::FLOAT
    }

    fn of(number: &Number, primitive: PrimitiveType) -> PrimitiveType {
        if primitive.is_float() || matches!(number.value(), NumberValue::Float(_)) {
            Self::FLOAT
        } else {
            Self::INTEGER
        }
    }
}
