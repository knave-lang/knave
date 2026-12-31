mod argument_contexts;
mod callee_signatures;
mod waiting_literals;

use rustc_hash::FxHashSet;

use self::argument_contexts::ArgumentContexts;
use self::waiting_literals::WaitingLiterals;
use super::bound_literal::BoundLiteral;
use super::declared_payloads::DeclaredPayloads;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::let_binder::LetBinder;
use super::rust_fallback::RustFallback;
use super::untyped::{
    LiteralContext, LiteralSuffixes, RustTypeRules, TemplateLiterals, TypedValues,
};
use crate::core::{BindingId, FieldLabel, Literal};
use crate::reader::Number;
use crate::source::Span;
use crate::types::stated_types::LocalSources;
use crate::types::{
    AccessPath, PassedCall, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct OpenLiterals {
    pub(super) suffixes: LiteralSuffixes,
    pub(super) presume_a_type: bool,
}

impl OpenLiterals {
    pub(super) fn of(
        program: &TypedProgram,
        callees: &GenericCallees,
        sources: &LocalSources,
    ) -> Self {
        let value = sources.function();
        let no_suffixes = LiteralSuffixes::default();
        let rules = RustTypeRules::new(sources, (program, callees.plan()), &no_suffixes)
            .with_closures_left_open();
        let typed_values = TypedValues::in_function(value, &rules, callees.settled_calls());
        let mut search = OpenLiteralSearch {
            program,
            contexts: ArgumentContexts::new(program, callees, typed_values),
            template_literals: TemplateLiterals::new(program, callees.plan()),
            binders: LetBinder::new(program, callees.plan()),
            spans: FxHashSet::default(),
            waiting: WaitingLiterals::default(),
        };
        match &value.kind {
            TypedExprKind::Fn(function) => search.block(&function.body, LiteralContext::Known),
            _ => search.expr(value, LiteralContext::Known),
        }
        Self {
            suffixes: LiteralSuffixes::new(search.spans),
            presume_a_type: search.waiting.need_the_function(),
        }
    }
}

struct OpenLiteralSearch<'a> {
    program: &'a TypedProgram,
    contexts: ArgumentContexts<'a>,
    template_literals: TemplateLiterals<'a>,
    binders: LetBinder<'a>,
    spans: FxHashSet<Span>,
    waiting: WaitingLiterals,
}

impl<'a> OpenLiteralSearch<'a> {
    fn expr(&mut self, expr: &TypedExpr, context: LiteralContext) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                self.literal(expr, number, context)
            }
            TypedExprKind::Fn(lambda) => {
                self.contexts.typed_values().enter_closure(lambda);
                self.block(&lambda.body, context)
            }
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.call(callee, arguments, context)
            }
            TypedExprKind::Control(control) => self.controlled(expr, control, context),
            TypedExprKind::Struct(structure) => self.structure(structure, context),
            TypedExprKind::Variant(binding, payloads, order) => {
                self.variant(*binding, &order.in_field_order(payloads), context)
            }
            _ => self.other_kind(expr, context),
        }
    }

    fn other_kind(&mut self, expr: &TypedExpr, context: LiteralContext) {
        match &expr.kind {
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => {
                self.expr(value, context)
            }
            TypedExprKind::Recur(arguments) => {
                self.each_argument(arguments, LiteralContext::Presumed)
            }
            TypedExprKind::Try { value, .. } | TypedExprKind::TraitObject(value, _) => {
                self.expr(value, LiteralContext::Presumed)
            }
            TypedExprKind::Assoc(value, path, item) => self.association(value, path, item),
            _ => {}
        }
    }

    fn literal(&mut self, literal: &TypedExpr, number: &Number, context: LiteralContext) {
        if RustFallback::gives(number, &literal.ty) {
            return;
        }
        self.waiting.add(context);
        if context == LiteralContext::Unknown {
            self.spans.insert(literal.span);
        }
    }

    fn association(&mut self, value: &TypedExpr, path: &AccessPath<TypedExpr>, item: &TypedExpr) {
        self.expr(value, LiteralContext::Presumed);
        let parts: Vec<&TypedExpr> = path.keys().chain([item]).collect();
        let context = self.contexts.beside(value, &parts);
        self.each_part(&parts, context);
    }

    fn each_part(&mut self, parts: &[&TypedExpr], context: LiteralContext) {
        for part in parts {
            self.expr(part, context);
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument], context: LiteralContext) {
        self.expr(callee, context);
        if let Some(literals) = self.template_literals.given_to(callee, arguments) {
            self.spans.extend(literals);
        }
        if !(arguments.iter()).any(|argument| self.contexts.are_read_by(&argument.value)) {
            return self.each_argument(arguments, LiteralContext::Known);
        }
        let contexts = self.contexts.of_call(callee, arguments, context);
        let earlier = self.waiting;
        let left_to_this_call = self.literals_left_to_the_call(arguments, contexts);
        let awaiting = self.waiting.on_an_enclosing_call_since(earlier);
        if awaiting > 0
            && self
                .contexts
                .typed_values()
                .include_each_argument(callee, arguments)
        {
            self.waiting.settle(awaiting);
        } else {
            self.waiting.leave_to_the_function(left_to_this_call);
        }
    }

    fn literals_left_to_the_call(
        &mut self,
        arguments: &[TypedArgument],
        contexts: Vec<LiteralContext>,
    ) -> usize {
        let mut left_to_the_call = 0;
        for (argument, context) in arguments.iter().zip(contexts) {
            let earlier = self.waiting;
            self.expr(&argument.value, context.within_an_argument());
            if context == LiteralContext::Presumed {
                left_to_the_call += self.waiting.on_an_enclosing_call_since(earlier);
            }
        }
        left_to_the_call
    }

    fn each_argument(&mut self, arguments: &[TypedArgument], context: LiteralContext) {
        for argument in arguments {
            self.expr(&argument.value, context);
        }
    }

    fn positions(&mut self, values: &[&TypedExpr], contexts: Vec<LiteralContext>) {
        for (value, context) in values.iter().zip(contexts) {
            self.expr(value, context);
        }
    }

    fn controlled(&mut self, expr: &TypedExpr, control: &TypedControl, context: LiteralContext) {
        match BoundLiteral::of(expr) {
            Some(literal) => self.expr(literal, context),
            None => self.control(control, context),
        }
    }

    fn control(&mut self, control: &TypedControl, context: LiteralContext) {
        match control {
            TypedControl::Block(block) => self.block(block, context),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, LiteralContext::Known);
                let branches = [then.as_ref(), otherwise.as_ref()];
                let contexts = self.contexts.of_branches(&branches.map(Some), context);
                self.positions(&branches, contexts);
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, LiteralContext::Unknown);
                let tails: Vec<Option<&TypedExpr>> =
                    matched.arms.iter().map(|arm| arm.body.tail()).collect();
                let contexts = self.contexts.of_branches(&tails, context);
                for (arm, context) in matched.arms.iter().zip(contexts) {
                    self.block(&arm.body, context);
                }
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, context: LiteralContext) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    let context = self.binders.context(binder, value);
                    self.expr(value, context.into())
                }
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, context),
                TypedBodyItem::Expr(value) => self.expr(value, LiteralContext::Unknown),
            }
        }
    }

    fn structure(&mut self, structure: &TypedStructExpr, context: LiteralContext) {
        match structure {
            TypedStructExpr::New(binding, fields) => self.construction(*binding, fields, context),
            TypedStructExpr::Update(_, base, fields) => {
                self.expr(base, context);
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                let context = self.contexts.beside(base, &values);
                self.each_part(&values, context);
            }
            TypedStructExpr::Field(owner, _) => self.expr(owner, LiteralContext::Unknown),
        }
    }

    fn construction(
        &mut self,
        binding: BindingId,
        fields: &[(FieldLabel, TypedExpr)],
        context: LiteralContext,
    ) {
        let declared = DeclaredPayloads::of_struct(self.program, binding, fields);
        let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
        let positions = GenericPositions::of_fields(declared.generics(), declared.types());
        let contexts = self
            .contexts
            .of_generic_values(&positions, &*values, context);
        self.positions(&values, contexts);
    }

    fn variant(&mut self, binding: BindingId, values: &[&TypedExpr], context: LiteralContext) {
        let declared = DeclaredPayloads::of_variant(self.program, binding);
        let positions = GenericPositions::of_fields(declared.generics(), declared.types());
        let contexts = self.contexts.of_generic_values(&positions, values, context);
        self.positions(values, contexts);
    }
}
