use rustc_hash::{FxHashMap, FxHashSet};

use super::mutated_places::MutatedPlaces;
use super::subtree::Subtree;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedMatch,
};

#[derive(Default)]
pub struct ValueFlows<'p> {
    values: FxHashMap<BindingId, Vec<&'p TypedExpr>>,
    takers: FxHashMap<BindingId, Vec<BindingId>>,
}

impl<'p> ValueFlows<'p> {
    pub fn in_function(function: &'p TypedLambda) -> Self {
        let mut found = Self::default();
        for (binder, value) in function.body.let_bindings() {
            found.bind(binder.binding, value);
        }
        for expr in function.body.expressions().flat_map(Subtree::of) {
            found.collect(expr);
        }
        found
    }

    pub fn values_reaching(&self, holder: BindingId) -> impl Iterator<Item = &'p TypedExpr> {
        self.takers_of(holder)
            .into_iter()
            .filter_map(|taker| self.values.get(&taker))
            .flatten()
            .copied()
    }

    fn takers_of(&self, holder: BindingId) -> FxHashSet<BindingId> {
        let mut found = FxHashSet::default();
        let mut pending = vec![holder];
        while let Some(next) = pending.pop() {
            if found.insert(next) {
                pending.extend(self.takers.get(&next).into_iter().flatten());
            }
        }
        found
    }

    fn collect(&mut self, expr: &'p TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => self.bind_patterns(matched),
            _ => {
                if let Some(call) = PassedCall::of(expr) {
                    self.pass(expr, &call);
                }
            }
        }
    }

    fn bind_patterns(&mut self, matched: &'p TypedMatch) {
        for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
            self.bind(binder.binding, &matched.value);
        }
    }

    fn pass(&mut self, expr: &'p TypedExpr, call: &PassedCall<'p>) {
        match &call.callee.kind {
            TypedExprKind::Fn(looped) => self.bind_loop(looped, call.arguments),
            _ => {
                for local in Self::locals_lent_by(expr) {
                    self.values.entry(local).or_default().push(expr);
                }
            }
        }
    }

    fn bind_loop(&mut self, looped: &'p TypedLambda, arguments: &'p [TypedArgument]) {
        let repeats: Vec<&TypedExpr> = (looped.body.expressions())
            .flat_map(Subtree::of)
            .filter(|expr| matches!(expr.kind, TypedExprKind::Recur(_)))
            .collect();
        for (parameter, argument) in looped.params.iter().zip(arguments) {
            self.bind(parameter.binding, &argument.value);
            for repeat in &repeats {
                self.bind(parameter.binding, repeat);
            }
        }
    }

    fn bind(&mut self, holder: BindingId, value: &'p TypedExpr) {
        self.values.entry(holder).or_default().push(value);
        for local in Self::locals_lent_by(value) {
            self.takers.entry(local).or_default().push(holder);
        }
    }

    fn locals_lent_by(value: &TypedExpr) -> FxHashSet<BindingId> {
        (Subtree::of(value).into_iter())
            .flat_map(MutatedPlaces::roots_in)
            .chain(Self::locals_outside_closures(value))
            .collect()
    }

    fn locals_outside_closures(value: &TypedExpr) -> Vec<BindingId> {
        match &value.kind {
            TypedExprKind::Fn(_) => Vec::new(),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => vec![*local],
            _ => (value.children().into_iter())
                .flat_map(Self::locals_outside_closures)
                .collect(),
        }
    }
}
