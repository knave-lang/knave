use std::cell::OnceCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::argument_place::ArgumentPlace;
use super::called_templates::CalledTemplates;
use super::cast_array::CastArray;
use super::constructor_template::ConstructorTemplate;
use super::declared_payloads::DeclaredPayloads;
use super::expected_parts::ExpectedParts;
use super::let_annotation::LetAnnotation;
use super::plan::EmitPlan;
use super::slice_place::SlicePlace;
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

    pub(super) fn template(&self, template: &RustTemplate, call: Span) -> Option<RustTemplate> {
        let array = CastArray::of(&template.template)?;
        let place = self.places().get(&call).copied();
        Some(RustTemplate {
            template: array.text_at(place.unwrap_or(SlicePlace::Inferred)).into(),
            ..template.clone()
        })
    }

    fn places(&self) -> &SlicePlaces {
        self.places
            .get_or_init(|| SlicePlaceSearch::new(self.program, self.plan).of_item(self.item))
    }
}

type SlicePlaces = FxHashMap<Span, SlicePlace>;

struct SlicePlaceSearch<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    types: ExpectedParts<'a>,
    places: SlicePlaces,
}

impl<'a> SlicePlaceSearch<'a> {
    fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            types: ExpectedParts::new(program),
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
            _ if let Some(call) = PassedCall::of(expr) => self.call(&call, &expr.ty, place),
            _ => self.value(expr, place),
        }
    }

    fn record(&mut self, expr: &TypedExpr, place: SlicePlace) {
        if self.is_cast_array(expr) {
            let place = if self.types.is_borrowed_slice(&expr.ty) {
                place
            } else {
                SlicePlace::Inferred
            };
            let strictest = self.places.entry(expr.span).or_insert(place);
            *strictest = place.max(*strictest);
        }
    }

    fn is_cast_array(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr)
            .and_then(|call| self.called_template(call.callee))
            .is_some_and(|template| CastArray::of(&template.template).is_some())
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

    fn call(&mut self, call: &PassedCall<'_>, result: &Type, place: SlicePlace) {
        self.expr(call.callee, SlicePlace::Inferred);
        let template = self.called_template(call.callee);
        let constructor = template
            .as_ref()
            .and_then(|template| ConstructorTemplate::of(&template.template));
        for (position, argument) in call.arguments.iter().enumerate() {
            let declared = self.argument_place(call.callee, position);
            let is_part = constructor.as_ref().is_some_and(|constructor| {
                let part = (position, &argument.value.ty);
                self.types.holds(result, constructor, part)
            });
            let argument_place = if is_part {
                place.of_a_part(declared)
            } else {
                declared
            };
            self.expr(&argument.value, argument_place);
        }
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
        ArgumentPlace::of(&parsed, argument)
    }

    fn parameter_place(&self, callee: &TypedExpr, position: usize) -> SlicePlace {
        self.global_type(callee)
            .and_then(Type::parameters)
            .and_then(|parameters| parameters.get(position))
            .map_or(SlicePlace::Inferred, SlicePlace::declared_as)
    }

    fn global_type(&self, callee: &TypedExpr) -> Option<&'a Type> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding)) = &callee.kind else {
            return None;
        };
        let definition = self.plan.definition(*binding)?;
        Some(&definition.scheme.body)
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
            self.expr(value, outer.of_a_part(SlicePlace::declared_as(declared)));
        }
    }
}
