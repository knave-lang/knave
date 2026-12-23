use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::borrowed_array::BorrowedArray;
use super::called_templates::CalledTemplates;
use super::declared_payloads::DeclaredPayloads;
use super::fragment::Code;
use super::let_annotation::LetAnnotation;
use super::plan::EmitPlan;
use super::type_context::TypeContext;
use super::types::{RustTypes, TypePosition};
use crate::core::ParsedTemplate;
use crate::source::Span;
use crate::types::{
    PassedCall, Type, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

pub(super) struct SliceCoercions<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    item: &'a TypedExpr,
    places: OnceCell<SlicePlaces>,
}

impl<'a> SliceCoercions<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        item: &'a TypedExpr,
    ) -> Self {
        Self {
            program,
            plan,
            item,
            places: OnceCell::new(),
        }
    }

    pub(super) fn cast_unless_coerced(
        &self,
        expr: &TypedExpr,
        types: &RustTypes<'_>,
        code: Code,
    ) -> Code {
        let Some(slice) = self.borrowed_slice(&expr.ty) else {
            return code;
        };
        let shown = types.show(&Type::shared(slice.clone()), TypePosition::Value);
        BorrowedArray::new(&code)
            .cast_to(&shown)
            .filter(|_| !self.places().coerce(expr.span))
            .unwrap_or(code)
    }

    fn borrowed_slice<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        SliceTypes::new(self.program).borrowed(ty)
    }

    fn places(&self) -> &SlicePlaces {
        self.places
            .get_or_init(|| SlicePlaceSearch::new(self.program, self.plan).of_item(self.item))
    }
}

#[derive(Clone, Copy)]
struct SliceTypes<'a> {
    program: &'a TypedProgram,
}

impl<'a> SliceTypes<'a> {
    fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    fn borrowed<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        match ty {
            Type::Ref(_, inner) if self.is_slice(inner) => Some(inner),
            _ => None,
        }
    }

    fn is_slice(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.program.declarations.types().rust_types().is_slice(*binding))
    }

    fn context_of(&self, declared: &Type) -> TypeContext {
        if self.borrowed(declared).is_some() || self.is_written_in_full(declared) {
            TypeContext::Known
        } else {
            TypeContext::Unknown
        }
    }

    fn is_written_in_full(&self, declared: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(declared, Type::Named(binding, _) if !rust_types.is_opaque(*binding))
            && declared.is_concrete()
    }
}

#[derive(Default)]
struct SlicePlaces {
    coerced: FxHashSet<Span>,
    inferred: FxHashSet<Span>,
}

impl SlicePlaces {
    fn coerce(&self, span: Span) -> bool {
        self.coerced.contains(&span) && !self.inferred.contains(&span)
    }

    fn add(&mut self, span: Span, context: TypeContext) {
        match context {
            TypeContext::Known => self.coerced.insert(span),
            TypeContext::Unknown => self.inferred.insert(span),
        };
    }
}

struct SlicePlaceSearch<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    types: SliceTypes<'a>,
    places: SlicePlaces,
}

impl<'a> SlicePlaceSearch<'a> {
    fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            types: SliceTypes::new(program),
            places: SlicePlaces::default(),
        }
    }

    fn of_item(mut self, item: &TypedExpr) -> SlicePlaces {
        match &item.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, TypeContext::Known),
            _ => self.expr(item, TypeContext::Known),
        }
        self.places
    }

    fn expr(&mut self, expr: &TypedExpr, context: TypeContext) {
        if self.types.borrowed(&expr.ty).is_some() {
            self.places.add(expr.span, context);
        }
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, TypeContext::Unknown),
            TypedExprKind::Control(control) => self.control(control, context),
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call),
            _ => self.value(expr, context),
        }
    }

    fn control(&mut self, control: &TypedControl, context: TypeContext) {
        match control {
            TypedControl::Block(block) => self.block(block, context),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, TypeContext::Known);
                self.expr(then, context);
                self.expr(otherwise, context);
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, TypeContext::Unknown);
                for arm in &matched.arms {
                    self.block(&arm.body, context);
                }
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, context: TypeContext) {
        let Some((tail, leading)) = block.items.split_last() else {
            return;
        };
        for item in leading {
            self.body_item(item, TypeContext::Unknown);
        }
        self.body_item(tail, context);
    }

    fn body_item(&mut self, item: &TypedBodyItem, context: TypeContext) {
        match item {
            TypedBodyItem::Let(binder, value) => {
                self.expr(value, LetAnnotation::new(self.program).context(binder));
            }
            TypedBodyItem::Expr(value) => self.expr(value, context),
        }
    }

    fn call(&mut self, call: &PassedCall<'_>) {
        self.expr(call.callee, TypeContext::Unknown);
        for (position, argument) in call.arguments.iter().enumerate() {
            let context = self.argument_context(call.callee, position);
            self.expr(&argument.value, context);
        }
    }

    fn argument_context(&self, callee: &TypedExpr, position: usize) -> TypeContext {
        if self.is_trait_method(callee) {
            return TypeContext::Unknown;
        }
        match CalledTemplates::new(self.program, self.plan).of(callee) {
            Some(template) => Self::template_context(&template.template, position),
            None => self.parameter_context(callee, position),
        }
    }

    fn is_trait_method(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding)) if methods.get(binding).is_some())
    }

    fn template_context(template: &str, argument: usize) -> TypeContext {
        let parsed =
            ParsedTemplate::parse(template).expect("the expansion stage checked the template");
        if BorrowedArray::serves_as_slice_in(&parsed, argument) {
            TypeContext::Known
        } else {
            TypeContext::Unknown
        }
    }

    fn parameter_context(&self, callee: &TypedExpr, position: usize) -> TypeContext {
        self.declared_type(callee)
            .parameters()
            .and_then(|parameters| parameters.get(position))
            .map_or(TypeContext::Unknown, |declared| {
                self.types.context_of(declared)
            })
    }

    fn declared_type<'t>(&self, callee: &'t TypedExpr) -> &'t Type
    where
        'a: 't,
    {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self
                .plan
                .definition(*binding)
                .map_or(&callee.ty, |definition| &definition.scheme.body),
            _ => &callee.ty,
        }
    }

    fn value(&mut self, expr: &TypedExpr, context: TypeContext) {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::New(binding, fields)) => {
                let declared = DeclaredPayloads::of_struct(self.program, *binding, fields);
                let values = fields.iter().map(|(_, value)| value);
                self.payloads(values.zip(declared.types()), context);
            }
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.program, *binding);
                let values = order.in_field_order(payloads).into_iter();
                self.payloads(values.zip(declared.types()), context);
            }
            _ => {
                for child in expr.children() {
                    self.expr(child, TypeContext::Unknown);
                }
            }
        }
    }

    fn payloads<'e>(
        &mut self,
        payloads: impl Iterator<Item = (&'e TypedExpr, &'a Type)>,
        outer: TypeContext,
    ) {
        for (value, declared) in payloads {
            let context = match outer {
                TypeContext::Known => TypeContext::Known,
                TypeContext::Unknown => self.types.context_of(declared),
            };
            self.expr(value, context);
        }
    }
}
