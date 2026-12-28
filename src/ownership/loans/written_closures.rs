use rustc_hash::{FxHashMap, FxHashSet};

use super::borrow_holding_types::BorrowHoldingTypes;
use crate::core::BindingId;
use crate::ownership::changed_locals::ChangedLocals;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::subtree::Subtree;
use crate::types::{
    PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
};

pub struct WrittenClosures<'e, 't> {
    bound: FxHashMap<BindingId, &'e TypedExpr>,
    types: &'t BorrowHoldingTypes<'t>,
}

impl<'e, 't> WrittenClosures<'e, 't> {
    pub fn in_definition(definition: &'e TypedExpr, types: &'t BorrowHoldingTypes<'t>) -> Self {
        let changed = ChangedLocals::in_value(definition);
        let lets = (definition.let_bindings()).map(|(binder, value)| (binder.binding, value));
        let bound = lets
            .chain(Self::matches_in(definition).flat_map(Self::bound_by_arms))
            .filter(|(binding, _)| !changed.contains(*binding))
            .collect();
        Self { bound, types }
    }

    fn matches_in(definition: &'e TypedExpr) -> impl Iterator<Item = &'e TypedMatch> {
        (Subtree::of(definition).into_iter()).filter_map(|expr| match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => Some(matched),
            _ => None,
        })
    }

    fn bound_by_arms(matched: &'e TypedMatch) -> impl Iterator<Item = (BindingId, &'e TypedExpr)> {
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.binders())
            .map(|binder| (binder.binding, matched.value.as_ref()))
    }

    pub fn are_all_behind<'c>(&self, closure: &'c TypedLambda) -> bool
    where
        'e: 'c,
    {
        let mut followed = FxHashSet::default();
        let mut pending = Self::captures_of(closure);
        while let Some(value) = pending.pop() {
            if !self.types.can_keep_a_closure(&value.ty) || !followed.insert(&raw const *value) {
                continue;
            }
            match self.givers_of(value) {
                Some(givers) => pending.extend(givers),
                None => return false,
            }
        }
        true
    }

    fn givers_of<'c>(&self, value: &'c TypedExpr) -> Option<Vec<&'c TypedExpr>>
    where
        'e: 'c,
    {
        match &value.kind {
            TypedExprKind::Fn(closure) => Some(Self::captures_of(closure)),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.bound.get(binding).map(|bound| vec![*bound])
            }
            TypedExprKind::Control(control) => Some(control.results()),
            _ if PassedCall::of(value).is_some() => None,
            _ => Some(value.children()),
        }
    }

    fn captures_of(closure: &TypedLambda) -> Vec<&TypedExpr> {
        let own = LocalDefinitions::default().of(closure);
        (closure.body.expressions())
            .flat_map(Subtree::of)
            .filter(|read| match read.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => !own.contains(&binding),
                _ => false,
            })
            .collect()
    }
}
