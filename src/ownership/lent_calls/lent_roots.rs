use rustc_hash::FxHashSet;

use super::binder_sources::BinderSources;
use crate::core::BindingId;
use crate::ownership::regions::KeepingTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct LentRoots<'c, 'p> {
    ties: &'c ResultTies<'p>,
    sources: BinderSources<'p>,
}

impl<'c, 'p> LentRoots<'c, 'p> {
    pub(super) fn within(definition: &'p TypedDefinition, ties: &'c ResultTies<'p>) -> Self {
        Self {
            ties,
            sources: BinderSources::within(definition),
        }
    }

    pub(super) fn sources(&self) -> &BinderSources<'p> {
        &self.sources
    }

    pub(super) fn of(&self, argument: &'p TypedExpr) -> FxHashSet<BindingId> {
        let mut reached = self.owners_of(argument);
        reached.retain(|binding| !self.sources.include(*binding));
        reached
    }

    pub(super) fn owners_of(&self, argument: &'p TypedExpr) -> FxHashSet<BindingId> {
        let mut owners = FxHashSet::default();
        let mut reached = FxHashSet::default();
        let mut pending = vec![argument];
        while let Some(expr) = pending.pop() {
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                    if !self.sources.include(*binding) || !self.ties.keep_a_borrow(&expr.ty) {
                        owners.insert(*binding);
                    }
                    if reached.insert(*binding) {
                        pending.extend(self.sources.of(*binding));
                    }
                }
                _ => pending.extend(self.lenders_of(expr)),
            }
        }
        owners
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
