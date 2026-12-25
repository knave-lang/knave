use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, ReferenceKind};
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(super) struct HeldLoans {
    holders: FxHashMap<BindingId, ReferenceKind>,
}

impl HeldLoans {
    pub(super) fn holders_in(&self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        let holders = self.holders.keys().copied();
        holders
            .filter(|holder| expr.mentions_local(*holder))
            .collect()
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
