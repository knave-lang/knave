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
    pub fn visit_directly_in(expr: &'e TypedExpr, visit: &mut impl FnMut(Self)) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => visit(Self {
                number,
                ty: &expr.ty,
                span: expr.span,
            }),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for arm in &matched.arms {
                    Self::visit_in_pattern(&arm.pattern, visit);
                }
            }
            _ => {}
        }
    }

    fn visit_in_pattern(pattern: &'e TypedPattern, visit: &mut impl FnMut(Self)) {
        match &pattern.kind {
            TypedPatternKind::Literal(Literal::Number(number), ty) => visit(Self {
                number,
                ty,
                span: pattern.span,
            }),
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                for part in parts {
                    Self::visit_in_pattern(part, visit);
                }
            }
            _ => {}
        }
    }
}
