use rustc_hash::FxHashSet;

use super::changed_places::ChangedPlaces;
use crate::core::BindingId;
use crate::types::TypedExpr;

pub struct ChangedLocals {
    changed: FxHashSet<BindingId>,
}

impl ChangedLocals {
    pub fn in_value(value: &TypedExpr) -> Self {
        let mut locals = Self::none();
        locals.collect(value);
        locals
    }

    pub fn none() -> Self {
        Self {
            changed: FxHashSet::default(),
        }
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.changed.contains(&binding)
    }

    pub fn are_mentioned_by(&self, value: &TypedExpr) -> bool {
        self.changed
            .iter()
            .any(|binding| value.mentions_local(*binding))
    }

    fn collect(&mut self, expr: &TypedExpr) {
        let changed = ChangedPlaces::of(expr);
        self.changed
            .extend(changed.into_iter().filter_map(TypedExpr::place_root));
        for child in expr.children() {
            self.collect(child);
        }
    }
}
