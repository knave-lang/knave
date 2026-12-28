use crate::types::{PassedCall, TypedExpr, TypedExprKind};

pub struct ValueParts;

impl ValueParts {
    pub fn any_within(form: &TypedExpr, is_met_by: &impl Fn(&TypedExpr) -> bool) -> bool {
        is_met_by(form) || Self::of(form).any(|part| Self::any_within(part, is_met_by))
    }

    pub fn of(form: &TypedExpr) -> impl Iterator<Item = &TypedExpr> {
        let called = PassedCall::of(form).map(|call| call.callee);
        (form.children().into_iter()).filter(move |part| match part.kind {
            TypedExprKind::Leaf(_) => false,
            TypedExprKind::Fn(_) => called.is_some_and(|called| std::ptr::eq(called, *part)),
            _ => true,
        })
    }
}
