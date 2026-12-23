use std::cell::OnceCell;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::borrowed_array::BorrowedArray;
use super::called_templates::CalledTemplates;
use super::constructed_values::ConstructedValues;
use super::declared_payloads::DeclaredPayloads;
use super::fragment::Code;
use super::let_annotation::LetAnnotation;
use super::plain_arrays::PlainArrays;
use super::plan::EmitPlan;
use super::slice_form::{SliceForm, SliceForms};
use super::slice_place::SlicePlace;
use super::slice_types::SliceTypes;
use super::types::{RustTypes, TypePosition};
use crate::core::{ParsedTemplate, RustTemplate};
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct SliceCoercions<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    item: &'a TypedExpr,
    places: OnceCell<SlicePlaces<'a>>,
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
        match self.places().form(expr) {
            SliceForm::Cast => {
                array.cast_to(&types.show(&Type::shared(slice.clone()), TypePosition::Value))
            }
            SliceForm::Index => array.sliced(),
            SliceForm::Array => code,
        }
    }

    fn places(&self) -> &SlicePlaces<'a> {
        self.places
            .get_or_init(|| self.settled(SliceForms::of(self.program, self.plan, self.item)))
    }

    fn settled(&self, forms: SliceForms<'a>) -> SlicePlaces<'a> {
        let places = SlicePlaceSearch::new(self.program, self.plan, forms).of_item(self.item);
        if places.are_settled() {
            places
        } else {
            self.settled(places.forms.keeping(places.plain))
        }
    }
}

struct SlicePlaces<'a> {
    forms: SliceForms<'a>,
    coerced: FxHashSet<Span>,
    inferred: FxHashSet<Span>,
    lent: FxHashSet<Span>,
    plain: PlainArrays,
}

impl<'a> SlicePlaces<'a> {
    fn new(forms: SliceForms<'a>) -> Self {
        Self {
            plain: forms.plain().clone(),
            forms,
            coerced: FxHashSet::default(),
            inferred: FxHashSet::default(),
            lent: FxHashSet::default(),
        }
    }

    fn are_settled(&self) -> bool {
        self.plain == *self.forms.plain()
    }

    fn form(&self, array: &TypedExpr) -> SliceForm {
        match self.forms.form(array) {
            SliceForm::Index if self.lent.contains(&array.span) => SliceForm::Array,
            form => form,
        }
    }

    fn coerce(&self, span: Span) -> bool {
        self.coerced.contains(&span) && !self.inferred.contains(&span)
    }

    fn add(&mut self, span: Span, place: SlicePlace) {
        match place {
            SlicePlace::Expected | SlicePlace::Read | SlicePlace::Unsliced => {
                self.coerced.insert(span);
            }
            SlicePlace::Inferred => {
                self.inferred.insert(span);
            }
            SlicePlace::Lent => {
                self.inferred.insert(span);
                self.lent.insert(span);
            }
        }
    }
}

struct SlicePlaceSearch<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    types: SliceTypes<'a>,
    values: ConstructedValues<'a>,
    places: SlicePlaces<'a>,
}

impl<'a> SlicePlaceSearch<'a> {
    fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>, forms: SliceForms<'a>) -> Self {
        Self {
            program,
            plan,
            types: SliceTypes::new(program),
            values: ConstructedValues::new(program, plan),
            places: SlicePlaces::new(forms),
        }
    }

    fn of_item(mut self, item: &TypedExpr) -> SlicePlaces<'a> {
        match &item.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, SlicePlace::Expected),
            _ => self.expr(item, SlicePlace::Expected),
        }
        self.places
    }

    fn expr(&mut self, expr: &TypedExpr, place: SlicePlace) {
        if self.types.borrowed(&expr.ty).is_some() {
            self.places.add(expr.span, place);
            self.keep_if_plain(expr, place);
        }
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, SlicePlace::Inferred),
            TypedExprKind::Control(control) => self.control(control, place),
            _ if self.stays_an_array(expr) => self.children(expr, SlicePlace::Unsliced),
            _ if let Some(call) = PassedCall::of(expr) => self.call(expr, &call, place),
            _ => self.value(expr, place),
        }
    }

    fn keep_if_plain(&mut self, array: &TypedExpr, place: SlicePlace) {
        let is_plain = match place {
            SlicePlace::Unsliced => true,
            SlicePlace::Inferred | SlicePlace::Lent => self.stays_an_array(array),
            SlicePlace::Expected | SlicePlace::Read => false,
        };
        if is_plain {
            self.places.plain.add(&self.values, array);
        }
    }

    fn stays_an_array(&self, expr: &TypedExpr) -> bool {
        self.values.array_length(expr).is_some() && self.places.form(expr) == SliceForm::Array
    }

    fn children(&mut self, expr: &TypedExpr, place: SlicePlace) {
        for child in expr.children() {
            self.expr(child, place);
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

    fn call(&mut self, expr: &TypedExpr, call: &PassedCall<'_>, place: SlicePlace) {
        self.expr(call.callee, SlicePlace::Inferred);
        let constructs = self.calls_a_constructor(call.callee);
        let result_borrows = !self.types.holds_no_borrow(&expr.ty);
        for (position, argument) in call.arguments.iter().enumerate() {
            let declared = self.argument_place(call.callee, position);
            let argument_place = if constructs {
                place.of_a_part(declared)
            } else if result_borrows && self.may_lend(call.callee, argument) {
                declared.lent()
            } else {
                declared
            };
            self.expr(&argument.value, argument_place);
        }
    }

    fn may_lend(&self, callee: &TypedExpr, argument: &TypedArgument) -> bool {
        argument.borrow != Borrow::None || self.called_template(callee).is_some()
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
            TypedExprKind::Borrow(..) => self.children(expr, place.of_a_borrowed_place()),
            _ => self.children(expr, SlicePlace::Lent),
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
