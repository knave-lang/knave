use rustc_hash::{FxHashMap, FxHashSet};

use super::loans::CaptureUses;
use super::subtree::Subtree;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct ReachableChanges<'p> {
    bound: FxHashMap<BindingId, &'p TypedExpr>,
}

impl<'p> ReachableChanges<'p> {
    pub fn in_function(function: &'p TypedLambda) -> Self {
        Self {
            bound: (function.body.let_bindings())
                .map(|(binder, value)| (binder.binding, value))
                .collect(),
        }
    }

    pub fn made_by(
        &self,
        expressions: impl Iterator<Item = &'p TypedExpr>,
    ) -> FxHashSet<BindingId> {
        CaptureUses::in_expressions(self.run_by(expressions))
            .into_iter()
            .filter(|used| used.kind == ReferenceKind::Mutable)
            .map(|changed| changed.place.root())
            .collect()
    }

    fn run_by(&self, expressions: impl Iterator<Item = &'p TypedExpr>) -> Vec<&'p TypedExpr> {
        let mut run: Vec<&TypedExpr> = expressions.collect();
        let mut pending = run.clone();
        let mut reached = FxHashSet::default();
        while let Some(next) = pending.pop() {
            for value in self.values_named_in(next, &mut reached) {
                run.extend(Self::closures_in(value));
                pending.push(value);
            }
        }
        run
    }

    fn values_named_in(
        &self,
        expr: &'p TypedExpr,
        reached: &mut FxHashSet<BindingId>,
    ) -> Vec<&'p TypedExpr> {
        Subtree::of(expr)
            .into_iter()
            .filter_map(|expr| match expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
                _ => None,
            })
            .filter(|local| reached.insert(*local))
            .filter_map(|local| self.bound.get(&local).copied())
            .collect()
    }

    fn closures_in(value: &'p TypedExpr) -> impl Iterator<Item = &'p TypedExpr> {
        (Subtree::of(value).into_iter()).filter(|expr| matches!(expr.kind, TypedExprKind::Fn(_)))
    }
}
