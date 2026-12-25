use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExpr};

pub(super) struct BinderTypes<'p> {
    by_binding: FxHashMap<BindingId, &'p Type>,
}

impl<'p> BinderTypes<'p> {
    pub(super) fn in_function(function: &'p TypedDefinition) -> Self {
        let mut types = Self {
            by_binding: FxHashMap::default(),
        };
        types.collect(&function.value);
        types
    }

    fn collect(&mut self, expr: &'p TypedExpr) {
        let binders = expr.binders().into_iter();
        (self.by_binding).extend(binders.map(|binder| (binder.binding, &binder.ty)));
        for child in expr.children() {
            self.collect(child);
        }
    }

    pub(super) fn of(&self, binding: BindingId) -> Option<&'p Type> {
        self.by_binding.get(&binding).copied()
    }
}
