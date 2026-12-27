use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, ReferenceKind};
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(super) struct HeldLoans {
    holders: FxHashMap<BindingId, ReferenceKind>,
}

impl HeldLoans {
    pub(super) fn holders_in(&self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        let mut used: FxHashSet<BindingId> = (self.holders.keys().copied())
            .filter(|holder| expr.mentions_local(*holder))
            .collect();
        if !used.is_empty() {
            Self::forget_bound(expr, &mut used);
        }
        used
    }

    fn forget_bound(expr: &TypedExpr, used: &mut FxHashSet<BindingId>) {
        for binder in expr.binders() {
            used.remove(&binder.binding);
        }
        for child in expr.children() {
            Self::forget_bound(child, used);
        }
    }

    pub(super) fn kind(&self, holder: BindingId) -> Option<ReferenceKind> {
        self.holders.get(&holder).copied()
    }

    pub(super) fn is_changing(&self, holder: BindingId) -> bool {
        self.kind(holder) == Some(ReferenceKind::Mutable)
    }

    pub(super) fn add(&mut self, holder: BindingId, lent: ReferenceKind) {
        self.holders.insert(holder, lent);
    }

    pub(super) fn strongest(
        lent: impl IntoIterator<Item = Option<ReferenceKind>>,
    ) -> Option<ReferenceKind> {
        lent.into_iter().flatten().reduce(|left, right| {
            if left == ReferenceKind::Mutable {
                left
            } else {
                right
            }
        })
    }
}
