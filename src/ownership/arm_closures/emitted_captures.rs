use rustc_hash::FxHashSet;

use super::emitted_argument::{Emission, EmittedArgument};
use super::emitted_templates::EmittedTemplates;
use super::literal_capture::LiteralCapture;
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

    pub fn of(&self, closure: &TypedExpr) -> LiteralCapture {
        if let Some(local) = self.first_captured_local(closure, Emission::Certain) {
            return LiteralCapture::Local(local);
        }
        match self.first_captured_local(closure, Emission::Possible) {
            Some(_) => LiteralCapture::Unsettled,
            None => LiteralCapture::Nothing,
        }
    }

    fn first_captured_local(&self, closure: &TypedExpr, emission: Emission) -> Option<BindingId> {
        let emitted = Subtree::reached(closure, |expr| self.emitted_children(expr, emission));
        Subtree::outer_locals(&emitted).find(|local| !self.nested_functions.contains(local))
    }

    fn emitted_children<'e>(&self, expr: &'e TypedExpr, emission: Emission) -> Vec<&'e TypedExpr> {
        if let TypedExprKind::Variant(variant, payloads, _) = &expr.kind {
            let payloads = self.templates.payloads_of_variant(*variant, payloads);
            return Self::emitted_at_least(emission, &payloads).collect();
        }
        match PassedCall::of(expr) {
            Some(call) => std::iter::once(call.callee)
                .chain(Self::emitted_at_least(
                    emission,
                    &self.templates.arguments_of_call(call),
                ))
                .collect(),
            None => expr.children(),
        }
    }

    fn emitted_at_least<'e>(
        emission: Emission,
        arguments: &[EmittedArgument<'e>],
    ) -> impl Iterator<Item = &'e TypedExpr> {
        (arguments.iter()).filter_map(move |argument| argument.emitted_at_least(emission))
    }
}
