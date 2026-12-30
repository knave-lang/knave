use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedMatch};

#[derive(Clone, Copy)]
pub(super) enum LocalSource<'e> {
    Bound(&'e TypedExpr),
    Matched(&'e TypedExpr),
}

impl<'e> LocalSource<'e> {
    pub(super) fn of_each_local_in(value: &'e TypedExpr) -> FxHashMap<BindingId, Self> {
        let bound = (value.let_bindings()).map(|(binder, value)| (binder.binding, value));
        (bound.map(|(local, value)| (local, Self::Bound(value))))
            .chain(Self::matches_in(value).flat_map(Self::of_each_binder))
            .collect()
    }

    fn matches_in(value: &'e TypedExpr) -> impl Iterator<Item = &'e TypedMatch> {
        (Subtree::of(value).into_iter()).filter_map(|part| match &part.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => Some(matched),
            _ => None,
        })
    }

    fn of_each_binder(matched: &'e TypedMatch) -> impl Iterator<Item = (BindingId, Self)> {
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.binders())
            .map(|binder| (binder.binding, Self::Matched(&matched.value)))
    }
}
