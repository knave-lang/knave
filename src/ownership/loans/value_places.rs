use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use crate::types::{TypedArm, TypedExpr, TypedExprKind};

pub struct ValuePlaces<'w> {
    rules: &'w LoanRules<'w>,
}

impl<'w> ValuePlaces<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self { rules }
    }

    pub fn copied_by(&self, read: &TypedExpr) -> Option<LoanPlace> {
        if read.ty.is_reference() || self.rules.moves(&read.ty) {
            return None;
        }
        match &read.kind {
            TypedExprKind::Deref(reference) => LoanPlace::of(reference),
            _ => LoanPlace::of(read),
        }
    }

    pub fn moved_by(&self, arm: &TypedArm, scrutinee: &TypedExpr) -> Option<LoanPlace> {
        let takes_a_value = arm
            .pattern
            .binders()
            .into_iter()
            .any(|binder| self.rules.moves(&binder.ty));
        LoanPlace::of(scrutinee).filter(|_| takes_a_value)
    }
}
