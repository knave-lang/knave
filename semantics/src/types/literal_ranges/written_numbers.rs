use super::super::typed::{TypedControl, TypedExpr, TypedExprKind, TypedLeaf};
use super::written_number::WrittenNumber;
use crate::core::Literal;

pub struct WrittenNumbers<'e> {
    expr: &'e TypedExpr,
}

impl<'e> WrittenNumbers<'e> {
    pub fn directly_in(expr: &'e TypedExpr) -> Self {
        Self { expr }
    }

    pub fn visit(&self, visit: &mut impl FnMut(WrittenNumber<'e>)) {
        match &self.expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                visit(WrittenNumber {
                    number,
                    ty: &self.expr.ty,
                    span: self.expr.span,
                })
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for arm in &matched.arms {
                    arm.pattern.visit_numbers(visit);
                }
            }
            _ => {}
        }
    }
}
