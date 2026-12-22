use super::matched_place::MatchedPlace;
use crate::core::FieldLabel;
use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedStructExpr};

pub enum CapturedExtent<'l> {
    Whole,
    Unlisted {
        update: &'l TypedExpr,
        fields: &'l [(FieldLabel, TypedExpr)],
    },
    Matched(MatchedPlace<'l>),
}

impl<'l> CapturedExtent<'l> {
    pub fn in_use(used: &'l TypedExpr) -> (&'l TypedExpr, Self) {
        match &used.kind {
            TypedExprKind::Struct(TypedStructExpr::Update(_, base, fields)) => {
                let update = used;
                (base, Self::Unlisted { update, fields })
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                (&matched.value, Self::Matched(MatchedPlace::of(matched)))
            }
            _ => (used, Self::Whole),
        }
    }
}
