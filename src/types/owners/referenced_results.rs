use crate::types::{TypedExpr, TypedExprKind};

pub struct ReferencedResults;

impl ReferencedResults {
    pub fn borrows_given_by(form: &TypedExpr) -> impl Iterator<Item = &TypedExpr> {
        let results = match &form.kind {
            TypedExprKind::Control(control) => control.results(),
            _ => Vec::new(),
        };
        results.into_iter().filter_map(Self::referenced_borrow)
    }

    fn referenced_borrow(result: &TypedExpr) -> Option<&TypedExpr> {
        match &result.kind {
            TypedExprKind::Borrow(_, value) if value.ty.is_reference() => Some(value),
            _ => None,
        }
    }
}
