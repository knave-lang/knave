use std::cell::OnceCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::borrowed_array::BorrowedArray;
use super::called_templates::CalledTemplates;
use super::declared_payloads::DeclaredPayloads;
use super::fragment::Code;
use super::let_annotation::LetAnnotation;
use super::plain_arrays::PlainArrays;
use super::plan::EmitPlan;
use super::slice_place::SlicePlace;
use super::slice_types::SliceTypes;
use super::template_arrays::TemplateArrays;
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

    pub(super) fn slice(&self, expr: &TypedExpr, types: &RustTypes<'_>, code: Code) -> Code {
        let Some(array) = TemplateArrays::new(self.program, self.plan).of_cases(expr) else {
            return code;
        };
        match self.places().of(expr) {
            SlicePlace::BorrowingReceiver => BorrowedArray::new(&code).unborrowed().unwrap_or(code),
            SlicePlace::Inferred if !self.places().plain.can_meet(&array) => {
                let slice = Type::shared(array.slice().clone());
                BorrowedArray::new(&code).cast_to(&types.show(&slice, TypePosition::Value))
            }
            SlicePlace::Read | SlicePlace::Expected | SlicePlace::Inferred => code,
        }
    }

    fn places(&self) -> &SlicePlaces {
        self.places
            .get_or_init(|| SlicePlaceSearch::new(self.program, self.plan).of_item(self.item))
    }
}

#[derive(Default)]
struct SlicePlaces {
    places: FxHashMap<Span, SlicePlace>,
    plain: PlainArrays,
}

impl SlicePlaces {
    fn of(&self, array: &TypedExpr) -> SlicePlace {
        let place = self.places.get(&array.span);
        place.copied().unwrap_or(SlicePlace::Inferred)
    }

    fn add(&mut self, array: &TypedExpr, place: SlicePlace) {
        let strictest = self.places.entry(array.span).or_insert(place);
        *strictest = place.max(*strictest);
    }
}

struct SlicePlaceSearch<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    types: SliceTypes<'a>,
    arrays: TemplateArrays<'a>,
    places: SlicePlaces,
}

impl<'a> SlicePlaceSearch<'a> {
    fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            types: SliceTypes::new(program),
            arrays: TemplateArrays::new(program, plan),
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

    fn expr(&mut self, expr: &TypedExpr, place: SlicePlace) {
        self.record(expr, place);
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, SlicePlace::Inferred),
            TypedExprKind::Control(control) => self.control(control, place),
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call, place),
            _ => self.value(expr, place),
        }
    }

    fn record(&mut self, expr: &TypedExpr, place: SlicePlace) {
        if self.arrays.of_cases(expr).is_some() {
            self.places.add(expr, place);
        } else if place == SlicePlace::Inferred {
            self.places.plain.add(self.arrays.kinds(expr));
        }
    }

    fn children(&mut self, expr: &TypedExpr) {
        for child in expr.children() {
            self.expr(child, SlicePlace::Inferred);
        }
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
        let constructs = self.calls_a_constructor(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            let declared = self.argument_place(call.callee, position);
            let argument_place = if constructs {
                place.of_a_part(declared)
            } else {
                declared
            };
            self.expr(&argument.value, argument_place);
        }
    }

    fn calls_a_constructor(&self, callee: &TypedExpr) -> bool {
        self.called_template(callee)
            .is_some_and(|template| TemplateArrays::is_constructor(&template.template))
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
        BorrowedArray::place_in(&parsed, argument)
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
            _ => self.children(expr),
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
