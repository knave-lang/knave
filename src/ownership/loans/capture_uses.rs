use std::ptr;

use super::loan_place::LoanPlace;
use crate::core::ReferenceKind;
use crate::ownership::captured_extent::CapturedExtent;
use crate::types::{ChangedRoot, PassedCall, TypedExpr, TypedExprKind, TypedLambda};

pub struct CaptureUse<'l> {
    pub place: LoanPlace,
    pub kind: ReferenceKind,
    pub read: &'l TypedExpr,
    pub extent: CapturedExtent<'l>,
}

#[derive(Default)]
pub struct CaptureUses<'l> {
    uses: Vec<CaptureUse<'l>>,
}

impl<'l> CaptureUses<'l> {
    pub fn in_body_of(lambda: &'l TypedLambda) -> Vec<CaptureUse<'l>> {
        let mut found = Self::default();
        for expr in lambda.body.expressions() {
            found.collect(expr);
        }
        found.uses
    }

    fn collect(&mut self, expr: &'l TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            return self.collect_call(&call);
        }
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, inner) => self.collect_changed(inner),
            _ => self.collect_read(expr),
        }
    }

    fn collect_read(&mut self, expr: &'l TypedExpr) {
        let (read, extent) = CapturedExtent::in_use(expr);
        let Some(place) = LoanPlace::of(read) else {
            return self.collect_children(expr);
        };
        self.uses.push(CaptureUse {
            place,
            kind: ReferenceKind::Shared,
            read,
            extent,
        });
        if !ptr::eq(read, expr) {
            let others = expr.children().into_iter();
            others
                .filter(|child| !ptr::eq(*child, read))
                .for_each(|child| self.collect(child));
        }
    }

    fn collect_call(&mut self, call: &PassedCall<'l>) {
        self.collect(call.callee);
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        for (position, argument) in call.arguments.iter().enumerate() {
            if ChangedRoot::takes_mutably(argument, parameters.get(position)) {
                self.collect_changed(&argument.value);
            } else {
                self.collect(&argument.value);
            }
        }
    }

    fn collect_changed(&mut self, expr: &'l TypedExpr) {
        match LoanPlace::of(expr) {
            Some(place) => self.uses.push(CaptureUse {
                place,
                kind: ReferenceKind::Mutable,
                read: expr,
                extent: CapturedExtent::Whole,
            }),
            None => self.collect(expr),
        }
    }

    fn collect_children(&mut self, expr: &'l TypedExpr) {
        for child in expr.children() {
            self.collect(child);
        }
    }
}
