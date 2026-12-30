use crate::types::{Type, TypedExpr, TypedExprKind};

pub struct LoanAnnotation;

impl LoanAnnotation {
    const REBORROWED: &'static str = ": &mut _";

    pub fn of(loan: &TypedExpr) -> &'static str {
        if Self::may_move_a_name(loan) {
            Self::REBORROWED
        } else {
            ""
        }
    }

    fn may_move_a_name(loan: &TypedExpr) -> bool {
        match &loan.kind {
            TypedExprKind::Control(control) => (control.results().into_iter())
                .any(|result| Self::is_a_mutable_name(result) || Self::may_move_a_name(result)),
            _ => false,
        }
    }

    fn is_a_mutable_name(result: &TypedExpr) -> bool {
        matches!(result.ty, Type::Mut(..)) && result.is_place()
    }
}
