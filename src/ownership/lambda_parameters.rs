use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

#[derive(Default)]
pub struct LambdaParameters {
    all: FxHashSet<BindingId>,
    unwritten: FxHashSet<BindingId>,
}

impl LambdaParameters {
    pub fn of(lambda: &TypedLambda) -> Self {
        let all = lambda.params.iter().map(|param| param.binding).collect();
        let mut unwritten = FxHashSet::default();
        Self::collect_unwritten(lambda, &mut unwritten);
        Self { all, unwritten }
    }

    fn collect_unwritten(lambda: &TypedLambda, unwritten: &mut FxHashSet<BindingId>) {
        let parameters = lambda.params.iter().filter(|param| !param.annotated);
        unwritten.extend(parameters.map(|param| param.binding));
        for expr in lambda.body.expressions() {
            Self::collect_nested_unwritten(expr, unwritten);
        }
    }

    fn collect_nested_unwritten(expr: &TypedExpr, unwritten: &mut FxHashSet<BindingId>) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            Self::collect_unwritten(lambda, unwritten);
            return;
        }
        for child in expr.children() {
            Self::collect_nested_unwritten(child, unwritten);
        }
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.all.contains(&binding)
    }

    pub fn is_unwritten(&self, binding: BindingId) -> bool {
        self.unwritten.contains(&binding)
    }
}
