use crate::core::FieldLabel;
use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedStructExpr};

#[derive(Clone, Copy)]
pub enum CapturedExtent<'l> {
    Whole,
    Updated(&'l [(FieldLabel, TypedExpr)]),
    Matched(&'l TypedMatch),
}

impl<'l> CapturedExtent<'l> {
    pub fn in_use(used: &'l TypedExpr) -> (&'l TypedExpr, Self) {
        match &used.kind {
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                (base, Self::Updated(fields))
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                (&matched.value, Self::Matched(matched))
            }
            _ => (used, Self::Whole),
        }
    }
}
