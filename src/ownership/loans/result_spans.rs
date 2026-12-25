use rustc_hash::FxHashSet;

use crate::source::Span;
use crate::types::{PassedCall, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct ResultSpans {
    spans: FxHashSet<Span>,
}

impl ResultSpans {
    pub fn of(value: &TypedExpr) -> Self {
        let mut results = Self::default();
        results.collect(value);
        results
    }

    pub fn contain(&self, span: Span) -> bool {
        self.spans.contains(&span)
    }

    fn collect(&mut self, value: &TypedExpr) {
        let tails: Vec<&TypedExpr> = match &value.kind {
            TypedExprKind::Control(control) => control.results(),
            _ => Self::loop_result(value).into_iter().collect(),
        };
        for tail in tails {
            self.spans.insert(tail.span);
            self.collect(tail);
        }
    }

    fn loop_result(value: &TypedExpr) -> Option<&TypedExpr> {
        match &PassedCall::of(value)?.callee.kind {
            TypedExprKind::Fn(lambda) => lambda.body.tail(),
            _ => None,
        }
    }
}
