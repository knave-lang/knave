use super::access::{Access, Move};
use super::loan_place::LoanPlace;
use super::move_rules::MoveRules;
use super::moving::Moving;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct MovedPart {
    pub place: LoanPlace,
    pub access: &'static dyn Access,
    pub moving: Moving,
    pub span: Span,
}

impl MovedPart {
    pub fn of(expr: &TypedExpr, rules: &MoveRules<'_>) -> Option<Self> {
        Some(Self {
            place: LoanPlace::of(expr)?,
            access: &Move,
            moving: rules.moving(&expr.ty)?,
            span: expr.span,
        })
    }
}
