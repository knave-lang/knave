use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedBinder, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedMatch,
};

#[derive(Default)]
pub(super) struct BinderSources<'p>(FxHashMap<BindingId, Vec<&'p TypedExpr>>);

impl<'p> BinderSources<'p> {
    pub(super) fn within(definition: &'p TypedDefinition) -> Self {
        let mut sources = Self::default();
        for (binder, value) in definition.value.let_bindings() {
            sources.add(binder, value);
        }
        sources.visit(&definition.value);
        sources
    }

    pub(super) fn of(&self, binding: BindingId) -> &[&'p TypedExpr] {
        self.0.get(&binding).map(Vec::as_slice).unwrap_or_default()
    }

    pub(super) fn include(&self, binding: BindingId) -> bool {
        self.0.contains_key(&binding)
    }

    fn visit(&mut self, expr: &'p TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind {
            self.add_arms(matched);
        }
        if let Some(call) = PassedCall::of(expr) {
            self.add_call(&call);
        }
        for child in expr.children() {
            self.visit(child);
        }
    }

    fn add_arms(&mut self, matched: &'p TypedMatch) {
        for binder in (matched.arms.iter()).flat_map(|arm| arm.pattern.binders()) {
            self.add(binder, &matched.value);
        }
    }

    fn add_call(&mut self, call: &PassedCall<'p>) {
        if let TypedExprKind::Fn(called) = &call.callee.kind {
            for (parameter, argument) in called.params.iter().zip(call.arguments) {
                self.add(parameter, &argument.value);
            }
        }
        for closure in call.arguments {
            if let TypedExprKind::Fn(lambda) = &closure.value.kind {
                self.add_items(&lambda.params, call);
            }
        }
    }

    fn add_items(&mut self, parameters: &'p [TypedBinder], call: &PassedCall<'p>) {
        for parameter in parameters {
            for argument in call.arguments {
                if argument.value.lambda_value().is_none() {
                    self.add(parameter, &argument.value);
                }
            }
        }
    }

    fn add(&mut self, binder: &TypedBinder, source: &'p TypedExpr) {
        self.0.entry(binder.binding).or_default().push(source);
    }
}
