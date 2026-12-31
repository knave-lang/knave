use super::template::RustOperator;
use crate::core::Literal;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct ShortCircuit<'e> {
    pub(super) operator: RustOperator,
    pub(super) value: &'e TypedExpr,
}

impl<'e> ShortCircuit<'e> {
    pub(super) fn of(then: &'e TypedExpr, otherwise: &'e TypedExpr) -> Option<Self> {
        let (operator, value) = match (
            Self::boolean_literal(then),
            Self::boolean_literal(otherwise),
        ) {
            (Some(true), None) => (RustOperator::or(), otherwise),
            (None, Some(false)) => (RustOperator::and(), then),
            _ => return None,
        };
        Some(Self { operator, value })
    }

    fn boolean_literal(expr: &TypedExpr) -> Option<bool> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(value))) => Some(*value),
            _ => None,
        }
    }
}
