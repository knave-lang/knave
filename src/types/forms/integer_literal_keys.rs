use super::LiteralKinds;
use crate::types::ty::Type;
use crate::types::unifier::LiteralKind;

pub(super) struct IntegerLiteralKeys<'c, C> {
    context: &'c C,
}

impl<'c, C: LiteralKinds> IntegerLiteralKeys<'c, C> {
    pub(super) fn new(context: &'c C) -> Self {
        Self { context }
    }

    pub(super) fn meet_a_float(&self, left: &Type, right: &Type) -> bool {
        let (left_parts, right_parts) = (left.parts(), right.parts());
        self.is_integer_literal(left) && self.is_float(right)
            || self.is_float(left) && self.is_integer_literal(right)
            || (left_parts.into_iter().zip(right_parts))
                .any(|(left, right)| self.meet_a_float(left, right))
    }

    fn is_integer_literal(&self, value: &Type) -> bool {
        self.literal_kind_of(value) == Some(LiteralKind::Integer)
    }

    fn is_float(&self, value: &Type) -> bool {
        matches!(value, Type::Primitive(primitive) if primitive.is_float())
            || self.literal_kind_of(value) == Some(LiteralKind::Float)
    }

    fn literal_kind_of(&self, value: &Type) -> Option<LiteralKind> {
        match value {
            Type::Var(var) => self.context.literal_kind(*var),
            _ => None,
        }
    }
}
