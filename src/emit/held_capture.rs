use crate::ownership::LoanPlace;
use crate::types::{RustLeaf, TypedExpr, TypedExprKind};

pub struct HeldCapture<'n> {
    capture: TypedExpr,
    name: &'n str,
}

impl<'n> HeldCapture<'n> {
    pub fn new(capture: TypedExpr, name: &'n str) -> Self {
        Self { capture, name }
    }

    pub fn replace_in(&self, expr: &mut TypedExpr) {
        if self.is_read_by(expr) {
            *expr = RustLeaf::new(self.name).typed(expr.ty.clone(), expr.span);
            return;
        }
        for child in expr.children_mut() {
            self.replace_in(child);
        }
    }

    fn is_read_by(&self, expr: &TypedExpr) -> bool {
        match (&self.capture.kind, &expr.kind) {
            (TypedExprKind::Deref(captured), TypedExprKind::Deref(read)) => {
                Self::are_one_place(captured, read)
            }
            _ => Self::are_one_place(&self.capture, expr),
        }
    }

    fn are_one_place(captured: &TypedExpr, read: &TypedExpr) -> bool {
        LoanPlace::of(captured).is_some_and(|captured| LoanPlace::of(read) == Some(captured))
    }
}
