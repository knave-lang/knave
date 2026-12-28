use super::access::Borrowing;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{ChangedRoot, PassedCall, TypedExpr, TypedExprKind, TypedLambda};

pub struct CaptureUse<'l> {
    pub place: LoanPlace,
    pub kind: ReferenceKind,
    pub read: &'l TypedExpr,
}

impl CaptureUse<'_> {
    pub fn span(&self) -> Span {
        self.read.span
    }

    pub fn as_a_copy(&self) -> PlaceAccess {
        PlaceAccess::new(self.place.clone(), &Borrowing, self.span())
    }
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
            _ => match LoanPlace::of(expr) {
                Some(place) => self.record(place, ReferenceKind::Shared, expr),
                None => self.collect_children(expr),
            },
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
            Some(place) => self.record(place, ReferenceKind::Mutable, expr),
            None => self.collect(expr),
        }
    }

    fn collect_children(&mut self, expr: &'l TypedExpr) {
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn record(&mut self, place: LoanPlace, kind: ReferenceKind, read: &'l TypedExpr) {
        self.uses.push(CaptureUse { place, kind, read });
    }
}
