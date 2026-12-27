use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct ChangedPositions {
    functions: FxHashMap<BindingId, FxHashSet<usize>>,
}

impl ChangedPositions {
    pub(super) fn include(&self, function: BindingId, position: usize) -> bool {
        (self.functions.get(&function)).is_some_and(|changed| changed.contains(&position))
    }

    pub(super) fn changed_by(&self, callee: &TypedExpr) -> Option<&FxHashSet<usize>> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => self.functions.get(&function),
            _ => None,
        }
    }

    pub(super) fn grow(&mut self, function: BindingId, changed: FxHashSet<usize>) -> bool {
        let known = self.functions.get(&function).map_or(0, FxHashSet::len);
        let grows = changed.len() > known;
        if grows {
            self.functions.insert(function, changed);
        }
        grows
    }
}
