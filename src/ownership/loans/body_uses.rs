use rustc_hash::FxHashSet;

use super::capture_use::CaptureUse;
use super::loan_place::LoanPlace;
use crate::core::{BindingId, ReferenceKind};
use crate::source::Span;
use crate::types::{ChangedRoot, PassedCall, TypedExpr, TypedExprKind, TypedLambda};

pub enum BodyUse<'l> {
    Place(CaptureUse),
    Closure(&'l TypedLambda),
}

pub struct BodyUses<'l> {
    pub uses: Vec<BodyUse<'l>>,
    pub bound: FxHashSet<BindingId>,
}

impl<'l> BodyUses<'l> {
    pub fn of(lambda: &'l TypedLambda) -> Self {
        let mut found = Self {
            uses: Vec::new(),
            bound: lambda.binders().map(|binder| binder.binding).collect(),
        };
        for expr in lambda.body.expressions() {
            found.collect(expr);
        }
        found
    }

    fn collect(&mut self, expr: &'l TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            return self.collect_call(&call);
        }
        match &expr.kind {
            TypedExprKind::Fn(closure) => self.uses.push(BodyUse::Closure(closure)),
            TypedExprKind::Borrow(ReferenceKind::Mutable, inner) => self.collect_changed(inner),
            _ => match LoanPlace::of(expr) {
                Some(place) => self.record(place, ReferenceKind::Shared, expr.span),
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
            Some(place) => self.record(place, ReferenceKind::Mutable, expr.span),
            None => self.collect(expr),
        }
    }

    fn collect_children(&mut self, expr: &'l TypedExpr) {
        let binders = expr.binders();
        self.bound
            .extend(binders.into_iter().map(|binder| binder.binding));
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn record(&mut self, place: LoanPlace, kind: ReferenceKind, span: Span) {
        self.uses
            .push(BodyUse::Place(CaptureUse { place, kind, span }));
    }
}
