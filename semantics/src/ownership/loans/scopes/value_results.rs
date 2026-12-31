use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

pub struct ValueResults;

impl ValueResults {
    pub fn innermost(value: &TypedExpr) -> Vec<&TypedExpr> {
        let results = Self::of(value);
        if results.is_empty() {
            vec![value]
        } else {
            results.into_iter().flat_map(Self::innermost).collect()
        }
    }

    pub fn of(value: &TypedExpr) -> Vec<&TypedExpr> {
        match &value.kind {
            TypedExprKind::Control(control) => control.results(),
            TypedExprKind::Call(callee, _) => TypedLambda::inlinable_literal(callee)
                .and_then(|lambda| lambda.body.tail())
                .into_iter()
                .collect(),
            _ => Vec::new(),
        }
    }
}
