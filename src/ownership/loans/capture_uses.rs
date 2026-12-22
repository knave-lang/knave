use super::loan_place::LoanPlace;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{ChangedRoot, PassedCall, TypedExpr, TypedExprKind, TypedLambda};

pub struct CaptureUse {
    pub place: LoanPlace,
    pub kind: ReferenceKind,
    pub span: Span,
}

#[derive(Default)]
pub struct CaptureUses {
    uses: Vec<CaptureUse>,
}

impl CaptureUses {
    pub fn in_body_of(lambda: &TypedLambda) -> Vec<CaptureUse> {
        Self::in_expressions(lambda.body.expressions())
    }

    pub fn in_expressions<'e>(
        expressions: impl IntoIterator<Item = &'e TypedExpr>,
    ) -> Vec<CaptureUse> {
        let mut found = Self::default();
        for expr in expressions {
            found.collect(expr);
        }
        found.uses
    }

    fn collect(&mut self, expr: &TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            return self.collect_call(&call);
        }
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, inner) => self.collect_changed(inner),
            _ => match LoanPlace::of(expr) {
                Some(place) => self.record(place, ReferenceKind::Shared, expr.span),
                None => self.collect_children(expr),
            },
        }
    }

    fn collect_call(&mut self, call: &PassedCall) {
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

    fn collect_changed(&mut self, expr: &TypedExpr) {
        match LoanPlace::of(expr) {
            Some(place) => self.record(place, ReferenceKind::Mutable, expr.span),
            None => self.collect(expr),
        }
    }

    fn collect_children(&mut self, expr: &TypedExpr) {
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn record(&mut self, place: LoanPlace, kind: ReferenceKind, span: Span) {
        self.uses.push(CaptureUse { place, kind, span });
    }
}
