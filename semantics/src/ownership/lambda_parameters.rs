use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::ChildVisit;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

#[derive(Default)]
pub struct LambdaParameters {
    all: FxHashSet<BindingId>,
    unwritten_here_or_nested: FxHashSet<BindingId>,
}

impl LambdaParameters {
    pub fn of(lambda: &TypedLambda) -> Self {
        let all = lambda.params.iter().map(|param| param.binding).collect();
        let mut unwritten_here_or_nested = FxHashSet::default();
        Self::collect_unwritten(lambda, &mut unwritten_here_or_nested);
        Self {
            all,
            unwritten_here_or_nested,
        }
    }

    fn collect_unwritten(lambda: &TypedLambda, found: &mut FxHashSet<BindingId>) {
        let parameters = lambda.params.iter().filter(|param| !param.annotated);
        found.extend(parameters.map(|param| param.binding));
        for expr in lambda.body.expressions() {
            Self::collect_nested_unwritten(expr, found);
        }
    }

    fn collect_nested_unwritten(expr: &TypedExpr, found: &mut FxHashSet<BindingId>) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            Self::collect_unwritten(lambda, found);
            return;
        }
        ChildVisit::of(expr).each(&mut |child| Self::collect_nested_unwritten(child, found));
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.all.contains(&binding)
    }

    pub fn is_written(&self, binding: BindingId) -> bool {
        self.contains(binding) && !self.is_unwritten_here_or_nested(binding)
    }

    pub fn is_unwritten_here_or_nested(&self, binding: BindingId) -> bool {
        self.unwritten_here_or_nested.contains(&binding)
    }
}
