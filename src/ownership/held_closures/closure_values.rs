use std::rc::Rc;

use super::call_signatures::CallSignatures;
use super::closure_value::ClosureValue;
use super::found_closures::FoundClosures;
use super::given_kinds::GivenKinds;
use super::held_closure_kinds::HeldClosureKinds;
use super::held_type_arguments::HeldTypeArguments;
use super::holder_parts::HolderParts;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    ClosureKind, FieldOrder, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(in crate::ownership) struct ClosureValues<'k> {
    found: FoundClosures<'k>,
    signatures: &'k CallSignatures<'k>,
    parts: HolderParts<'k>,
}

impl<'k> ClosureValues<'k> {
    pub(in crate::ownership) fn new(
        found: FoundClosures<'k>,
        signatures: &'k CallSignatures<'k>,
        parts: HolderParts<'k>,
    ) -> Self {
        Self {
            found,
            signatures,
            parts,
        }
    }

    pub(in crate::ownership) fn binding_kinds(&self, binding: BindingId) -> GivenKinds {
        (self.found.bindings.kinds().get(binding))
            .unwrap_or_else(|| GivenKinds::always(self.found.parameters.kind(binding)))
    }

    pub(in crate::ownership) fn kinds(&self, value: &TypedExpr) -> GivenKinds {
        if !matches!(value.ty, Type::Function(..)) {
            return GivenKinds::CALLABLE_AGAIN;
        }
        self.function_kinds(value)
    }

    fn function_kinds(&self, value: &TypedExpr) -> GivenKinds {
        match &value.kind {
            TypedExprKind::Fn(lambda) => GivenKinds::new(lambda.kind, lambda.facts.kind_when_taken)
                .taking(lambda.facts.taken_captures),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.binding_kinds(*binding),
            TypedExprKind::Call(callee, arguments) => self.call_kinds(value, callee, arguments),
            TypedExprKind::Control(control) => self.control_kinds(control),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                GivenKinds::always(self.field_kind(owner, label))
            }
            TypedExprKind::Try { value, .. } => GivenKinds::always(self.tried_kind(value)),
            TypedExprKind::Leaf(
                TypedLeaf::Global(_, _) | TypedLeaf::Rust(_) | TypedLeaf::Literal(_),
            )
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(TypedStructExpr::New(..) | TypedStructExpr::Update(..))
            | TypedExprKind::Recur(_)
            | TypedExprKind::Infer(_)
            | TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => GivenKinds::CALLABLE_AGAIN,
        }
    }

    fn call_kinds(
        &self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> GivenKinds {
        match &callee.kind {
            TypedExprKind::Leaf(_) if self.signatures.signature(callee).is_some() => {
                let mut result = HeldClosureKinds::all_fn(&call.ty);
                HeldValues { closures: *self }.raise_from_call(&mut result, callee, arguments);
                GivenKinds::always(HeldClosureKinds::outermost(&result))
            }
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                GivenKinds::always(self.found.results.kind(*function))
            }
            _ => self
                .returned_by(callee)
                .map_or(GivenKinds::CALLABLE_AGAIN, |returned| returned.kinds),
        }
    }

    fn control_kinds(&self, control: &TypedControl) -> GivenKinds {
        let tails = control.tails().into_iter();
        GivenKinds::strongest(tails.map(|tail| self.kinds(tail)))
    }

    fn field_kind(&self, owner: &TypedExpr, label: &FieldLabel) -> ClosureKind {
        let owner = self.ty(owner);
        (self.parts.field_type(&owner, label))
            .map_or(ClosureKind::Fn, |field| HeldClosureKinds::outermost(&field))
    }

    fn tried_kind(&self, tried: &TypedExpr) -> ClosureKind {
        (HeldValues { closures: *self }.success_type(tried)).map_or(ClosureKind::Fn, |success| {
            HeldClosureKinds::outermost(&success)
        })
    }

    pub(in crate::ownership) fn held_type(&self, value: &TypedExpr) -> Option<Type> {
        (value.ty.holds_function()).then(|| self.ty(value))
    }

    pub(super) fn ty(&self, value: &TypedExpr) -> Type {
        HeldValues { closures: *self }.ty(value)
    }

    pub(in crate::ownership) fn closure(&self, value: &TypedExpr) -> Option<Rc<ClosureValue>> {
        if !matches!(value.ty, Type::Function(..)) {
            return None;
        }
        Some(Rc::new(ClosureValue {
            kinds: self.kinds(value),
            capture: self.capture(value),
            returned: self.returned_by(value),
        }))
    }

    fn returned_by(&self, callee: &TypedExpr) -> Option<Rc<ClosureValue>> {
        match &callee.kind {
            TypedExprKind::Fn(lambda) => self.closure(lambda.body.tail()?),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.found.bindings.returned_by(*binding)
            }
            TypedExprKind::Call(inner, _) => self.returned_by(inner)?.returned.clone(),
            _ => None,
        }
    }

    pub(in crate::ownership) fn capture(&self, value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => lambda.facts.capture_behind(lambda.kind),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.found.bindings.capture_of(*binding)
            }
            TypedExprKind::Call(callee, _) => self.returned_by(callee)?.capture,
            _ => None,
        }
    }
}

struct HeldValues<'k> {
    closures: ClosureValues<'k>,
}

impl HeldValues<'_> {
    fn ty(&self, value: &TypedExpr) -> Type {
        let mut held = HeldClosureKinds::all_fn(&value.ty);
        if value.ty.holds_function() {
            self.raise(&mut held, value);
        }
        held
    }

    fn ty_when_taken(&self, value: &TypedExpr) -> Type {
        match &value.ty {
            Type::Function(_, parameters, result) => Type::Function(
                self.closures.kinds(value).taken(),
                parameters.clone(),
                result.clone(),
            ),
            _ => self.ty(value),
        }
    }

    fn raise(&self, held: &mut Type, value: &TypedExpr) {
        match held {
            Type::Function(kind, _, _) => *kind = self.closures.kinds(value).named(),
            _ => self.raise_holder(held, value),
        }
    }

    fn raise_holder(&self, held: &mut Type, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.raise_from_local(held, *binding),
            TypedExprKind::Call(callee, arguments) => self.raise_from_call(held, callee, arguments),
            TypedExprKind::Control(control) => self.raise_from_control(held, control),
            TypedExprKind::Variant(variant, payloads, order) => {
                let payloads = self.payload_types(payloads, order);
                (self.closures.parts).raise_from_payloads(held, *variant, &payloads);
            }
            TypedExprKind::Struct(structure) => self.raise_from_structure(held, structure),
            _ => self.raise_from_inner(held, value),
        }
    }

    fn raise_from_inner(&self, held: &mut Type, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Borrow(_, inner) => self.raise_from(held, inner),
            TypedExprKind::Try { value, .. } => self.raise_from_tried(held, value),
            TypedExprKind::Assoc(base, keys, item) => {
                self.raise_from(held, base);
                self.raise_from_item(held, keys.len(), item);
            }
            TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Call(..)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(_)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Infer(_)
            | TypedExprKind::Control(_)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => {}
        }
    }

    fn raise_from_item(&self, held: &mut Type, depth: usize, item: &TypedExpr) {
        HeldClosureKinds::of(&self.ty_when_taken(item)).raise_item_in(held, depth);
    }

    fn success_type(&self, tried: &TypedExpr) -> Option<Type> {
        match self.ty(tried) {
            Type::Named(_, parts) => parts.into_iter().next(),
            _ => None,
        }
    }

    fn raise_from_tried(&self, held: &mut Type, tried: &TypedExpr) {
        if let Some(success) = self.success_type(tried) {
            HeldClosureKinds::of(&success).raise_in(held);
        }
    }

    fn raise_from_local(&self, held: &mut Type, binding: BindingId) {
        if let Some(known) = self.closures.found.bindings.held_by(binding) {
            HeldClosureKinds::of(known).raise_in(held);
        }
    }

    fn payload_types(&self, payloads: &[TypedExpr], order: &FieldOrder) -> Vec<Type> {
        (order.in_field_order(payloads).into_iter())
            .map(|payload| self.ty_when_taken(payload))
            .collect()
    }

    fn raise_from(&self, held: &mut Type, value: &TypedExpr) {
        HeldClosureKinds::of(&self.ty(value)).raise_in(held);
    }

    fn raise_from_call(&self, held: &mut Type, callee: &TypedExpr, arguments: &[TypedArgument]) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = &callee.kind
            && let Some(result) = self.closures.found.results.get(*function)
        {
            HeldClosureKinds::of(result).raise_in(held);
        }
        if let Some(signature) = self.closures.signatures.signature(callee)
            && let Type::Function(_, parameters, result) = signature.as_ref()
        {
            let held_type = |argument: &TypedExpr| self.closures.held_type(argument);
            HeldTypeArguments::given(parameters, arguments, held_type).raise_in(held, result);
        }
    }

    fn raise_from_control(&self, held: &mut Type, control: &TypedControl) {
        for tail in control.tails() {
            self.raise_from(held, tail);
        }
    }

    fn raise_from_structure(&self, held: &mut Type, structure: &TypedStructExpr) {
        match structure {
            TypedStructExpr::New(_, fields) => self.raise_from_fields(held, fields),
            TypedStructExpr::Update(_, base, fields) => {
                self.raise_from(held, base);
                self.raise_from_fields(held, fields);
            }
            TypedStructExpr::Field(owner, label) => {
                let owner = self.ty(owner);
                if let Some(field) = self.closures.parts.field_type(&owner, label) {
                    HeldClosureKinds::of(&field).raise_in(held);
                }
            }
        }
    }

    fn raise_from_fields(&self, held: &mut Type, fields: &[(FieldLabel, TypedExpr)]) {
        for (label, value) in fields {
            (self.closures.parts).raise_from_field(held, label, &self.ty_when_taken(value));
        }
    }
}
