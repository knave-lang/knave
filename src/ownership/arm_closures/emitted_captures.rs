use rustc_hash::FxHashSet;

use super::closure_literal::ClosureLiteral;
use super::emitted_templates::EmittedTemplates;
use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::{PassedCall, TiedClosure, TypedBinder, TypedExpr, TypedExprKind, TypedProgram};

pub struct EmittedCaptures<'p> {
    program: &'p TypedProgram,
    templates: EmittedTemplates<'p>,
    nested_functions: FxHashSet<BindingId>,
}

impl<'p> EmittedCaptures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            templates: EmittedTemplates::new(program),
            nested_functions: FxHashSet::default(),
        }
    }

    pub fn record_let(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if TiedClosure::of(self.program, binder, value)
            .is_some_and(|closure| closure.is_a_nested_function())
        {
            self.nested_functions.insert(binder.binding);
        }
    }

    pub fn settled_literal(&self, closure: &'p TypedExpr) -> Option<ClosureLiteral<'p>> {
        let emitted = Subtree::reached(closure, |expr| self.surely_emitted_children(expr));
        let captured = self.first_captured_local(&emitted);
        let is_settled =
            captured.is_some() || self.first_captured_local(&Subtree::of(closure)).is_none();
        is_settled.then(|| ClosureLiteral::new(closure, captured))
    }

    fn first_captured_local(&self, expressions: &[&TypedExpr]) -> Option<BindingId> {
        Subtree::outer_locals(expressions).find(|local| !self.nested_functions.contains(local))
    }

    fn surely_emitted_children<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if let TypedExprKind::Variant(variant, payloads, _) = &expr.kind {
            let emitted = self.templates.surely_emitted_payloads(*variant, payloads);
            return emitted.into_iter().flatten().collect();
        }
        match PassedCall::of(expr) {
            Some(call) => std::iter::once(call.callee)
                .chain((self.templates.surely_emitted_arguments(call).into_iter()).flatten())
                .collect(),
            None => expr.children(),
        }
    }
}
