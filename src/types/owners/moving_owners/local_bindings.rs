use rustc_hash::FxHashMap;

use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedControl, TypedDefinition, TypedExpr, TypedExprKind};

#[derive(Default)]
pub(super) struct LocalBindings<'p> {
    types: FxHashMap<BindingId, &'p Type>,
    values: FxHashMap<BindingId, (&'p TypedExpr, ValuePart)>,
}

impl<'p> LocalBindings<'p> {
    pub(super) fn in_function(function: &'p TypedDefinition) -> Self {
        let mut bindings = Self::default();
        bindings.collect(&function.value);
        for (binder, value) in function.value.let_bindings() {
            (bindings.values).insert(binder.binding, (value, ValuePart::default()));
        }
        bindings
    }

    fn collect(&mut self, expr: &'p TypedExpr) {
        let binders = expr.binders().into_iter();
        (self.types).extend(binders.map(|binder| (binder.binding, &binder.ty)));
        self.bind_patterns(expr);
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn bind_patterns(&mut self, expr: &'p TypedExpr) {
        let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind else {
            return;
        };
        for arm in &matched.arms {
            for (binder, part) in ValuePart::each_bound_by(&arm.pattern) {
                (self.values).insert(binder.binding, (&matched.value, part));
            }
        }
    }

    pub(super) fn type_of(&self, binding: BindingId) -> Option<&'p Type> {
        self.types.get(&binding).copied()
    }

    pub(super) fn value_of(&self, binding: BindingId) -> Option<&(&'p TypedExpr, ValuePart)> {
        self.values.get(&binding)
    }
}
