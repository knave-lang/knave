use super::super::ty::Type;
use super::super::typed::{TypedControl, TypedExpr, TypedExprKind, TypedLeaf};
use super::super::typed::{TypedPattern, TypedPatternKind};
use crate::core::Literal;
use crate::reader::Number;
use crate::source::Span;

pub struct WrittenNumber<'e> {
    pub number: &'e Number,
    pub ty: &'e Type,
    pub span: Span,
}

impl<'e> WrittenNumber<'e> {
    pub fn all_directly_in(expr: &'e TypedExpr) -> Vec<Self> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => vec![Self {
                number,
                ty: &expr.ty,
                span: expr.span,
            }],
            TypedExprKind::Control(TypedControl::Match(matched)) => (matched.arms.iter())
                .flat_map(|arm| Self::all_in_pattern(&arm.pattern))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn all_in_pattern(pattern: &'e TypedPattern) -> Vec<Self> {
        match &pattern.kind {
            TypedPatternKind::Literal(Literal::Number(number), ty) => vec![Self {
                number,
                ty,
                span: pattern.span,
            }],
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                parts.iter().flat_map(Self::all_in_pattern).collect()
            }
            _ => Vec::new(),
        }
    }
}
