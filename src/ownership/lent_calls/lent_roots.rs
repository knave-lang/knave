use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::regions::KeepingTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct LentRoots<'c, 'p> {
    ties: &'c ResultTies<'p>,
    bound: FxHashMap<BindingId, &'p TypedExpr>,
}

impl<'c, 'p> LentRoots<'c, 'p> {
    pub(super) fn within(definition: &'p TypedDefinition, ties: &'c ResultTies<'p>) -> Self {
        Self {
            ties,
            bound: (definition.value.let_bindings())
                .map(|(binder, value)| (binder.binding, value))
                .collect(),
        }
    }

    pub(super) fn of(&self, argument: &'p TypedExpr) -> FxHashSet<BindingId> {
        let mut reached = FxHashSet::default();
        let mut pending = vec![argument];
        while let Some(expr) = pending.pop() {
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                    if reached.insert(*binding) {
                        pending.extend(self.bound.get(binding));
                    }
                }
                _ => pending.extend(self.lenders_of(expr)),
            }
        }
        reached.retain(|binding| !self.bound.contains_key(binding));
        reached
    }

    fn lenders_of(&self, expr: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
            | TypedExprKind::Borrow(_, owner)
            | TypedExprKind::Deref(owner) => vec![owner],
            TypedExprKind::Fn(_) => Vec::new(),
            TypedExprKind::Control(control) => control.tails(),
            _ => (expr.children().into_iter())
                .filter(|child| self.ties.keep_a_borrow(&child.ty))
                .collect(),
        }
    }
}
