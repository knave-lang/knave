use rustc_hash::FxHashSet;

use super::emitted_names::EmittedNames;
use super::emitted_templates::EmittedTemplates;
use super::filled_template::{Emission, FilledTemplate};
use super::literal_capture::LiteralCapture;
use crate::core::{BindingId, ParsedTemplate};
use crate::ownership::subtree::Subtree;
use crate::types::{
    PassedCall, TiedClosure, TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct EmittedCaptures<'p> {
    program: &'p TypedProgram,
    templates: EmittedTemplates<'p>,
    names: EmittedNames<'p>,
    nested_functions: FxHashSet<BindingId>,
}

impl<'p> EmittedCaptures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            templates: EmittedTemplates::new(program),
            names: EmittedNames::new(&program.bindings),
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

    pub fn record_call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        if self.templates.read_of_call(callee, |_| ()).is_none() {
            return;
        }
        for argument in arguments {
            if let TypedExprKind::Fn(closure) = &argument.value.kind {
                self.names.record_template_closure(closure);
            }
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
            return self.emitted_payloads(*variant, payloads, emission);
        }
        match PassedCall::of(expr) {
            Some(call) => self.emitted_call(call, emission),
            None => expr.children(),
        }
    }

    fn emitted_payloads<'e>(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
        emission: Emission,
    ) -> Vec<&'e TypedExpr> {
        let payloads: Vec<&TypedExpr> = payloads.iter().collect();
        match self.templates.of_variant(variant) {
            Some(template) => self.emitted_arguments(template, &payloads, emission),
            None => payloads,
        }
    }

    fn emitted_call<'e>(&self, call: PassedCall<'e>, emission: Emission) -> Vec<&'e TypedExpr> {
        let arguments: Vec<&TypedExpr> = (call.arguments.iter())
            .map(|argument| &argument.value)
            .collect();
        let written = self.written_by_template(call.callee, &arguments, emission);
        std::iter::once(call.callee)
            .chain(written.unwrap_or(arguments))
            .collect()
    }

    fn written_by_template<'e>(
        &self,
        callee: &TypedExpr,
        arguments: &[&'e TypedExpr],
        emission: Emission,
    ) -> Option<Vec<&'e TypedExpr>> {
        (self.templates).read_of_call(callee, |template| {
            self.emitted_arguments(template, arguments, emission)
        })
    }

    fn emitted_arguments<'e>(
        &self,
        template: &ParsedTemplate,
        arguments: &[&'e TypedExpr],
        emission: Emission,
    ) -> Vec<&'e TypedExpr> {
        FilledTemplate::new(&self.names, template, arguments).emitted_arguments(emission)
    }
}
