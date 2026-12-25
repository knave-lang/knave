use super::binder_sources::BinderSources;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(super) struct CalledClosure<'p> {
    pub(super) lambda: &'p TypedLambda,
    pub(super) arguments: Vec<&'p TypedExpr>,
}

pub(super) struct CalledClosures<'c, 'p> {
    sources: &'c BinderSources<'p>,
    calls: Vec<PassedCall<'p>>,
}

impl<'c, 'p> CalledClosures<'c, 'p> {
    pub(super) fn within(function: &'p TypedLambda, sources: &'c BinderSources<'p>) -> Self {
        let mut closures = Self {
            sources,
            calls: Vec::new(),
        };
        for expr in function.body.expressions() {
            closures.collect_calls(expr);
        }
        closures
    }

    fn collect_calls(&mut self, expr: &'p TypedExpr) {
        self.calls.extend(PassedCall::of(expr));
        for child in expr.children() {
            self.collect_calls(child);
        }
    }

    pub(super) fn reached_from(&self, tail: &'p TypedExpr) -> Vec<CalledClosure<'p>> {
        let mut reached: Vec<CalledClosure<'p>> = Vec::new();
        let mut pending = vec![tail];
        let mut visited: Vec<BindingId> = Vec::new();
        while let Some(expr) = pending.pop() {
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                    if !visited.contains(binding) {
                        visited.push(*binding);
                        pending.extend(self.sources.of(*binding));
                        reached.extend(self.called_by_name(*binding));
                    }
                }
                TypedExprKind::Fn(lambda) => pending.extend(lambda.body.tail()),
                TypedExprKind::Control(control) => pending.extend(control.tails()),
                _ => pending.extend(expr.children()),
            }
        }
        reached
    }

    fn called_by_name(&self, name: BindingId) -> Option<CalledClosure<'p>> {
        let lambda = (self.sources.of(name).iter()).find_map(|source| source.lambda_value())?;
        let calls: Vec<&PassedCall<'p>> = (self.calls.iter())
            .filter(|call| Self::is_named(call.callee, name))
            .collect();
        (!calls.is_empty()).then(|| CalledClosure {
            lambda,
            arguments: (calls.into_iter())
                .flat_map(|call| call.arguments)
                .map(|argument| &argument.value)
                .collect(),
        })
    }

    fn is_named(callee: &TypedExpr, name: BindingId) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(called)) if *called == name)
    }
}
