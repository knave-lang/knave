use rustc_hash::FxHashSet;

use super::filled_template::{Emission, FilledTemplate};
use super::literal_capture::LiteralCapture;
use crate::core::{BindingId, BindingKind, ParsedTemplate, VariantInfo};
use crate::ownership::subtree::Subtree;
use crate::types::{
    ClauseChoice, PassedCall, TiedClosure, TypedBinder, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct EmittedCaptures<'p> {
    program: &'p TypedProgram,
    clauses: ClauseChoice<'p>,
    nested_functions: FxHashSet<BindingId>,
}

impl<'p> EmittedCaptures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            clauses: ClauseChoice::new(program),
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
        match self.variant_template(variant) {
            Some(template) => self.emitted_arguments(template, &payloads, emission),
            None => payloads,
        }
    }

    fn variant_template(&self, variant: BindingId) -> Option<&'p ParsedTemplate> {
        let BindingKind::Variant(_, VariantInfo { owner, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            return None;
        };
        let rust = (self.program.declarations.types().enums().get(owner)?.rust).as_ref()?;
        rust.template_clause.then_some(&*rust.template)
    }

    fn emitted_call<'e>(&self, call: PassedCall<'e>, emission: Emission) -> Vec<&'e TypedExpr> {
        let arguments: Vec<&TypedExpr> = (call.arguments.iter())
            .map(|argument| &argument.value)
            .collect();
        let emitted = (self.clauses).read_selected_template(call.callee, None, |template| {
            Some(self.emitted_arguments(template, &arguments, emission))
        });
        std::iter::once(call.callee)
            .chain(emitted.unwrap_or(arguments))
            .collect()
    }

    fn emitted_arguments<'e>(
        &self,
        template: &ParsedTemplate,
        arguments: &[&'e TypedExpr],
        emission: Emission,
    ) -> Vec<&'e TypedExpr> {
        FilledTemplate::new(&self.program.bindings, template, arguments).emitted_arguments(emission)
    }
}
