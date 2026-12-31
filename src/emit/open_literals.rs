use rustc_hash::FxHashSet;

use super::bound_literal::BoundLiteral;
use super::declared_payloads::DeclaredPayloads;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::let_binder::LetBinder;
use super::rust_fallback::RustFallback;
use super::type_anchor::TypeAnchor;
use super::untyped::{
    BranchContexts, GivenValues, LiteralContext, LiteralSuffixes, PassedValues, RustTypeRules,
    TemplateLiterals, TypedValues,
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
        let mut search = OpenLiteralSearch {
            program,
            callees,
            template_literals: TemplateLiterals::new(program, callees.plan()),
            anchor: TypeAnchor::new(callees),
            typed_values: TypedValues::in_function(value, &rules),
            binders: LetBinder::new(program, callees.plan()),
            spans: FxHashSet::default(),
            presumed: Vec::new(),
        };
        match &value.kind {
            TypedExprKind::Fn(function) => search.block(&function.body, LiteralContext::Known),
            _ => search.expr(value, LiteralContext::Known),
        }
        Self {
            suffixes: LiteralSuffixes::new(search.spans),
            presume_a_type: !search.presumed.is_empty(),
        }
    }
}

struct OpenLiteralSearch<'a> {
    program: &'a TypedProgram,
    callees: &'a GenericCallees<'a>,
    template_literals: TemplateLiterals<'a>,
    anchor: TypeAnchor<'a>,
    typed_values: TypedValues<'a>,
    binders: LetBinder<'a>,
    spans: FxHashSet<Span>,
    presumed: Vec<Span>,
}

impl<'a> OpenLiteralSearch<'a> {
    fn expr(&mut self, expr: &TypedExpr, context: LiteralContext) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                self.literal(expr, number, context)
            }
            TypedExprKind::Fn(lambda) => {
                self.typed_values.enter_closure(lambda);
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
        match context {
            LiteralContext::Known => {}
            LiteralContext::Presumed => self.presumed.push(literal.span),
            LiteralContext::Unknown => {
                self.spans.insert(literal.span);
            }
        }
    }

    fn association(&mut self, value: &TypedExpr, path: &AccessPath<TypedExpr>, item: &TypedExpr) {
        self.expr(value, LiteralContext::Presumed);
        let context = self.typed_values.beside(value);
        for part in path.keys().chain([item]) {
            self.expr(part, context);
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument], context: LiteralContext) {
        self.expr(callee, context);
        if let Some(literals) = self.template_literals.given_to(callee, arguments) {
            self.spans.extend(literals);
        }
        if !(arguments.iter()).any(|argument| LiteralContext::is_read_by(&argument.value)) {
            return self.each_argument(arguments, LiteralContext::Known);
        }
        let contexts = self.argument_contexts(callee, arguments, context);
        for (argument, context) in arguments.iter().zip(contexts) {
            self.expr(&argument.value, context);
        }
    }

    fn argument_contexts(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        context: LiteralContext,
    ) -> Vec<LiteralContext> {
        let mut contexts = match self.callees.positions_of_callee(callee) {
            Some(positions) => self.of_generic_values(&positions, arguments, context),
            None if self.callees.declares_its_types(callee) => {
                vec![LiteralContext::Known; arguments.len()]
            }
            None => self.of_undeclared_places(callee, arguments),
        };
        if contexts.contains(&LiteralContext::Presumed)
            && self.typed_values.include_each_argument(callee, arguments)
        {
            (contexts.iter_mut())
                .filter(|context| **context == LiteralContext::Presumed)
                .for_each(|presumed| *presumed = LiteralContext::Known);
        }
        let conversions = self.program.templates.borrows.conversions(callee);
        for (position, conversion) in conversions.iter().flat_map(|passed| passed.iter()) {
            if conversion.leaves_argument_type_open() {
                contexts[*position] = LiteralContext::Unknown;
            }
        }
        contexts
    }

    fn of_undeclared_places(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Vec<LiteralContext> {
        match &callee.kind {
            TypedExprKind::Fn(closure) => (closure.params.iter())
                .map(|parameter| self.typed_values.beside_parameter(parameter))
                .collect(),
            _ => vec![LiteralContext::Presumed; arguments.len()],
        }
    }

    fn of_generic_values(
        &self,
        positions: &GenericPositions,
        values: &(impl PassedValues + ?Sized),
        context: LiteralContext,
    ) -> Vec<LiteralContext> {
        let given = GivenValues::new(values, &self.anchor, &self.typed_values);
        positions.contexts(&given, context)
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
                let contexts = self.branches().contexts(&branches.map(Some), context);
                self.positions(&branches, contexts);
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, LiteralContext::Unknown);
                let tails: Vec<Option<&TypedExpr>> =
                    matched.arms.iter().map(|arm| arm.body.tail()).collect();
                let contexts = self.branches().contexts(&tails, context);
                for (arm, context) in matched.arms.iter().zip(contexts) {
                    self.block(&arm.body, context);
                }
            }
        }
    }

    fn branches(&self) -> BranchContexts<'_, 'a> {
        BranchContexts::new(&self.anchor, &self.typed_values)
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
                let of_fields = self.typed_values.beside(base);
                for (_, value) in fields {
                    self.expr(value, of_fields);
                }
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
        let contexts = self.of_generic_values(&positions, &*values, context);
        self.positions(&values, contexts);
    }

    fn variant(&mut self, binding: BindingId, values: &[&TypedExpr], context: LiteralContext) {
        let declared = DeclaredPayloads::of_variant(self.program, binding);
        let positions = GenericPositions::of_fields(declared.generics(), declared.types());
        let contexts = self.of_generic_values(&positions, values, context);
        self.positions(values, contexts);
    }
}
