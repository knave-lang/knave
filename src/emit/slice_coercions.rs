use std::cell::OnceCell;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::borrowed_array::BorrowedArray;
use super::called_templates::CalledTemplates;
use super::constructed_values::ConstructedValues;
use super::declared_payloads::DeclaredPayloads;
use super::fragment::Code;
use super::let_annotation::LetAnnotation;
use super::named_items::NamedItems;
use super::plan::EmitPlan;
use super::slice_place::SlicePlace;
use super::slice_types::SliceTypes;
use super::types::{RustTypes, TypePosition};
use crate::core::{ParsedTemplate, RustTemplate};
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
        let Some(slice) = SliceTypes::new(self.program).borrowed(&expr.ty) else {
            return code;
        };
        let array = BorrowedArray::new(&code);
        if !array.is_array() || self.places().coerce(expr.span) {
            return code;
        }
        if NamedItems::new(self.program, self.plan).fill(expr) {
            array.cast_to(&types.show(&Type::shared(slice.clone()), TypePosition::Value))
        } else {
            array.sliced()
        }
    }

    fn places(&self) -> &SlicePlaces {
        self.places
            .get_or_init(|| SlicePlaceSearch::new(self.program, self.plan).of_item(self.item))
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

    fn add(&mut self, span: Span, place: SlicePlace) {
        match place {
            SlicePlace::Expected | SlicePlace::Read => self.coerced.insert(span),
            SlicePlace::Inferred => self.inferred.insert(span),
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
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, SlicePlace::Expected),
            _ => self.expr(item, SlicePlace::Expected),
        }
        self.places
    }

    fn expr(&mut self, expr: &TypedExpr, outer: SlicePlace) {
        let place = if self.stays_an_array(expr) {
            SlicePlace::Expected
        } else {
            outer
        };
        if self.types.borrowed(&expr.ty).is_some() {
            self.places.add(expr.span, place);
        }
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, SlicePlace::Inferred),
            TypedExprKind::Control(control) => self.control(control, place),
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call, place),
            _ => self.value(expr, place),
        }
    }

    fn stays_an_array(&self, expr: &TypedExpr) -> bool {
        let items = NamedItems::new(self.program, self.plan);
        items.borrow_a_temporary(expr) && !items.fill(expr)
    }

    fn control(&mut self, control: &TypedControl, place: SlicePlace) {
        match control {
            TypedControl::Block(block) => self.block(block, place),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, SlicePlace::Expected);
                self.expr(then, place.of_a_branch());
                self.expr(otherwise, place.of_a_branch());
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value, SlicePlace::Inferred);
                for arm in &matched.arms {
                    self.block(&arm.body, place.of_a_branch());
                }
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, place: SlicePlace) {
        let Some((tail, leading)) = block.items.split_last() else {
            return;
        };
        for item in leading {
            self.body_item(item, SlicePlace::Inferred);
        }
        self.body_item(tail, place);
    }

    fn body_item(&mut self, item: &TypedBodyItem, place: SlicePlace) {
        match item {
            TypedBodyItem::Let(binder, value) => {
                self.expr(
                    value,
                    LetAnnotation::new(self.program).context(binder).into(),
                );
            }
            TypedBodyItem::Expr(value) => self.expr(value, place),
        }
    }

    fn call(&mut self, call: &PassedCall<'_>, place: SlicePlace) {
        self.expr(call.callee, SlicePlace::Inferred);
        let passes_place = place == SlicePlace::Expected && self.calls_a_constructor(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            let place = if passes_place {
                SlicePlace::Expected
            } else {
                self.argument_place(call.callee, position)
            };
            self.expr(&argument.value, place);
        }
    }

    fn calls_a_constructor(&self, callee: &TypedExpr) -> bool {
        self.called_template(callee)
            .is_some_and(|template| ConstructedValues::is_constructor(&template.template))
    }

    fn called_template(&self, callee: &TypedExpr) -> Option<Rc<RustTemplate>> {
        CalledTemplates::new(self.program, self.plan).of(callee)
    }

    fn argument_place(&self, callee: &TypedExpr, position: usize) -> SlicePlace {
        if self.is_trait_method(callee) {
            return SlicePlace::Inferred;
        }
        match self.called_template(callee) {
            Some(template) => Self::template_place(&template.template, position),
            None => self.parameter_place(callee, position),
        }
    }

    fn is_trait_method(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding)) if methods.get(binding).is_some())
    }

    fn template_place(template: &str, argument: usize) -> SlicePlace {
        let parsed =
            ParsedTemplate::parse(template).expect("the expansion stage checked the template");
        if BorrowedArray::serves_as_slice_in(&parsed, argument) {
            SlicePlace::Read
        } else {
            SlicePlace::Inferred
        }
    }

    fn parameter_place(&self, callee: &TypedExpr, position: usize) -> SlicePlace {
        self.declared_type(callee)
            .parameters()
            .and_then(|parameters| parameters.get(position))
            .map_or(SlicePlace::Inferred, |declared| {
                self.types.place_of(declared)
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

    fn value(&mut self, expr: &TypedExpr, place: SlicePlace) {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::New(binding, fields)) => {
                let declared = DeclaredPayloads::of_struct(self.program, *binding, fields);
                let values = fields.iter().map(|(_, value)| value);
                self.payloads(values.zip(declared.types()), place);
            }
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.program, *binding);
                let values = order.in_field_order(payloads).into_iter();
                self.payloads(values.zip(declared.types()), place);
            }
            _ => {
                for child in expr.children() {
                    self.expr(child, SlicePlace::Inferred);
                }
            }
        }
    }

    fn payloads<'e>(
        &mut self,
        payloads: impl Iterator<Item = (&'e TypedExpr, &'a Type)>,
        outer: SlicePlace,
    ) {
        for (value, declared) in payloads {
            self.expr(value, outer.of_a_part(self.types.place_of(declared)));
        }
    }
}
