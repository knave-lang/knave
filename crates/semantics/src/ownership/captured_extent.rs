use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedStructExpr};

pub enum CapturedExtent<'l> {
    Whole,
    Updated,
    Matched(&'l TypedMatch),
}

impl<'l> CapturedExtent<'l> {
    pub fn in_use(used: &'l TypedExpr) -> (&'l TypedExpr, Self) {
        match &used.kind {
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, _)) => (base, Self::Updated),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                (&matched.value, Self::Matched(matched))
            }
            _ => (used, Self::Whole),
        }
    }
}
