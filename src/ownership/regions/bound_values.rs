use rustc_hash::FxHashMap;

use crate::core::{BindingId, ReferenceKind};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct BoundValues {
    by_local: FxHashMap<BindingId, TypedExpr>,
}

impl BoundValues {
    pub(super) fn bind(&mut self, local: BindingId, value: &TypedExpr) {
        if let TypedExprKind::Fn(_) | TypedExprKind::Borrow(ReferenceKind::Shared, _) = value.kind {
            self.by_local.insert(local, value.clone());
        }
    }

    pub(super) fn behind<'e>(&'e self, expr: &'e TypedExpr) -> &'e TypedExpr {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.by_local.get(&local).unwrap_or(expr)
            }
            _ => expr,
        }
    }
}
