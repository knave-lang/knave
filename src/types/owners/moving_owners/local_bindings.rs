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
            bindings.bind(binder.binding, value);
        }
        bindings
    }

    fn collect(&mut self, expr: &'p TypedExpr) {
        let binders = expr.binders().into_iter();
        (self.types).extend(binders.map(|binder| (binder.binding, &binder.ty)));
        self.bind_values(expr);
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn bind_values(&mut self, expr: &'p TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for arm in &matched.arms {
                    for (binder, part) in ValuePart::each_bound_by(&arm.pattern) {
                        (self.values).insert(binder.binding, (&matched.value, part));
                    }
                }
            }
            TypedExprKind::Call(callee, arguments)
                if let TypedExprKind::Fn(body) = &callee.kind =>
            {
                for (param, argument) in body.params.iter().zip(arguments) {
                    self.bind(param.binding, &argument.value);
                }
            }
            _ => {}
        }
    }

    fn bind(&mut self, binding: BindingId, value: &'p TypedExpr) {
        (self.values).insert(binding, (value, ValuePart::default()));
    }

    pub(super) fn type_of(&self, binding: BindingId) -> Option<&'p Type> {
        self.types.get(&binding).copied()
    }

    pub(super) fn value_of(&self, binding: BindingId) -> Option<&(&'p TypedExpr, ValuePart)> {
        self.values.get(&binding)
    }
}
