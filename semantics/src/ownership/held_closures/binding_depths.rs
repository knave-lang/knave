use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ChildVisit;
use crate::types::{TypedExpr, TypedExprKind, TypedModule};

#[derive(Default)]
pub(in crate::ownership) struct BindingDepths {
    depths: FxHashMap<BindingId, usize>,
}

impl BindingDepths {
    const OUTSIDE_EVERY_LAMBDA: usize = 0;

    pub(in crate::ownership) fn of(modules: &[TypedModule]) -> Self {
        let mut depths = Self::default();
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            depths.record(&definition.value, Self::OUTSIDE_EVERY_LAMBDA);
        }
        depths
    }

    pub(super) fn is_bound_within(&self, binding: BindingId, lambda_depth: usize) -> bool {
        self.depths
            .get(&binding)
            .is_some_and(|depth| *depth >= lambda_depth)
    }

    fn record(&mut self, expr: &TypedExpr, depth: usize) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            let inner = depth + 1;
            for binder in lambda.binders() {
                self.depths.insert(binder.binding, inner);
            }
            for child in lambda.body.expressions() {
                self.record(child, inner);
            }
            return;
        }
        for binder in expr.binders() {
            self.depths.insert(binder.binding, depth);
        }
        ChildVisit::of(expr).each(&mut |child| self.record(child, depth));
    }
}
