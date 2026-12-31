use super::loan_place::LoanPlace;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{
    ChangedRoot, FieldPlace, PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda,
};

pub struct CaptureUse<'e> {
    pub ty: &'e Type,
    pub local: &'e Type,
    pub place: LoanPlace,
    pub kind: ReferenceKind,
    pub span: Span,
}

#[derive(Default)]
pub struct CaptureUses<'e> {
    uses: Vec<CaptureUse<'e>>,
}

impl<'e> CaptureUses<'e> {
    pub fn in_body_of(lambda: &'e TypedLambda) -> Vec<CaptureUse<'e>> {
        let mut found = Self::default();
        for expr in lambda.body.expressions() {
            found.collect(expr);
        }
        found.uses
    }

    fn collect(&mut self, expr: &'e TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            return self.collect_call(&call);
        }
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, inner) => self.collect_changed(inner),
            _ => match expr.field_place() {
                Some(place) => self.record(&place, ReferenceKind::Shared, expr),
                None => self.collect_children(expr),
            },
        }
    }

    fn collect_call(&mut self, call: &PassedCall<'e>) {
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

    fn collect_changed(&mut self, expr: &'e TypedExpr) {
        match expr.field_place() {
            Some(place) => self.record(&place, ReferenceKind::Mutable, expr),
            None => self.collect(expr),
        }
    }

    fn collect_children(&mut self, expr: &'e TypedExpr) {
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn record(&mut self, place: &FieldPlace<'e>, kind: ReferenceKind, used: &'e TypedExpr) {
        self.uses.push(CaptureUse {
            ty: &used.ty,
            local: place.root_type,
            place: place.into(),
            kind,
            span: used.span,
        });
    }
}
