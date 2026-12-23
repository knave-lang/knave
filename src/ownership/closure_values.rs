use std::rc::Rc;

use super::binding_closures::BindingClosures;
use super::call_signatures::CallSignatures;
use super::closure_value::ClosureValue;
use super::held_closure_kinds::HeldClosureKinds;
use super::held_type_arguments::HeldTypeArguments;
use super::held_types::HeldTypes;
use super::holder_parts::HolderParts;
use super::kind_map::KindMap;
use crate::core::{BindingId, FieldLabel};
use crate::types::{
    ClosureKind, FieldOrder, Type, TypedArgument, TypedBlock, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(super) struct FoundClosures<'k> {
    pub(super) parameters: &'k KindMap,
    pub(super) bindings: &'k BindingClosures,
    pub(super) results: &'k HeldTypes,
}

#[derive(Clone, Copy)]
pub(super) struct ClosureValues<'k> {
    found: FoundClosures<'k>,
    signatures: &'k CallSignatures<'k>,
    parts: HolderParts<'k>,
}

impl<'k> ClosureValues<'k> {
    pub(super) fn new(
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

    pub(super) fn binding_kind(&self, binding: BindingId) -> ClosureKind {
        self.found
            .bindings
            .kinds()
            .get(binding)
            .unwrap_or_else(|| self.found.parameters.kind(binding))
    }

    pub(super) fn kind(&self, value: &TypedExpr) -> ClosureKind {
        if !matches!(value.ty, Type::Function(..)) {
            return ClosureKind::Fn;
        }
        self.function_kind(value)
    }

    fn function_kind(&self, value: &TypedExpr) -> ClosureKind {
        match &value.kind {
            TypedExprKind::Fn(lambda) => lambda.kind,
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.binding_kind(*binding),
            TypedExprKind::Call(callee, arguments) => self.call_kind(value, callee, arguments),
            TypedExprKind::Control(control) => self.control_kind(control),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.field_kind(owner, label)
            }
            TypedExprKind::Try { value, .. } => self.tried_kind(value),
            _ => ClosureKind::Fn,
        }
    }

    fn call_kind(
        &self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> ClosureKind {
        match &callee.kind {
            TypedExprKind::Leaf(_) if self.signatures.signature(callee).is_some() => {
                let mut result = HeldClosureKinds::all_fn(&call.ty);
                HeldValues { closures: *self }.raise_from_call(&mut result, callee, arguments);
                HeldClosureKinds::outermost(&result)
            }
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => self.found.results.kind(*function),
            _ => self
                .returned_by(callee)
                .map_or(ClosureKind::Fn, |returned| returned.kind),
        }
    }

    fn control_kind(&self, control: &TypedControl) -> ClosureKind {
        match control {
            TypedControl::Block(block) => self.block_kind(block),
            TypedControl::If(_, then, otherwise) => self.kind(then).max(self.kind(otherwise)),
            TypedControl::Match(matched) => (matched.arms.iter())
                .map(|arm| self.block_kind(&arm.body))
                .max()
                .unwrap_or(ClosureKind::Fn),
        }
    }

    fn field_kind(&self, owner: &TypedExpr, label: &FieldLabel) -> ClosureKind {
        let owner = HeldValues { closures: *self }.ty(owner);
        (self.parts.field_type(&owner, label))
            .map_or(ClosureKind::Fn, |field| HeldClosureKinds::outermost(&field))
    }

    fn tried_kind(&self, tried: &TypedExpr) -> ClosureKind {
        (HeldValues { closures: *self }.success_type(tried)).map_or(ClosureKind::Fn, |success| {
            HeldClosureKinds::outermost(&success)
        })
    }

    fn block_kind(&self, block: &TypedBlock) -> ClosureKind {
        block
            .tail()
            .map_or(ClosureKind::Fn, |value| self.kind(value))
    }

    pub(super) fn held_type(&self, value: &TypedExpr) -> Option<Type> {
        (value.ty.holds_function()).then(|| HeldValues { closures: *self }.ty(value))
    }

    pub(super) fn changed_holders(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Vec<(BindingId, Type)> {
        HeldValues { closures: *self }.changed_by_call(callee, arguments)
    }

    pub(super) fn closure(&self, value: &TypedExpr) -> Option<Rc<ClosureValue>> {
        if !matches!(value.ty, Type::Function(..)) {
            return None;
        }
        Some(Rc::new(ClosureValue {
            kind: self.kind(value),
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

    pub(super) fn capture(&self, value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => Self::lambda_capture(lambda),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.found.bindings.capture_of(*binding)
            }
            TypedExprKind::Call(callee, _) => self.returned_by(callee)?.capture,
            _ => None,
        }
    }

    fn lambda_capture(lambda: &TypedLambda) -> Option<BindingId> {
        match lambda.kind {
            ClosureKind::Fn => None,
            ClosureKind::FnMut => lambda.facts.changed_capture.map(|(binding, _)| binding),
            ClosureKind::FnOnce => lambda
                .facts
                .first_moved_capture()
                .map(|(binding, _)| binding),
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

    fn raise(&self, held: &mut Type, value: &TypedExpr) {
        match held {
            Type::Function(kind, _, _) => *kind = self.closures.kind(value),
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
            _ => {}
        }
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
            .map(|payload| self.ty(payload))
            .collect()
    }

    fn raise_from(&self, held: &mut Type, value: &TypedExpr) {
        HeldClosureKinds::of(&self.ty(value)).raise_in(held);
    }

    fn raise_from_call(&self, held: &mut Type, callee: &TypedExpr, arguments: &[TypedArgument]) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &callee.kind
            && let Some(result) = self.closures.found.results.get(*function)
        {
            HeldClosureKinds::of(result).raise_in(held);
        }
        if let Some(signature) = self.closures.signatures.signature(callee)
            && let Type::Function(_, parameters, result) = signature.as_ref()
        {
            self.type_arguments(parameters, arguments)
                .raise_in(held, result);
        }
    }

    fn changed_by_call(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Vec<(BindingId, Type)> {
        if !(arguments.iter()).any(|argument| argument.value.ty.holds_function()) {
            return Vec::new();
        }
        let signature = self.closures.signatures.signature(callee);
        let Some(parameters) = signature.as_deref().and_then(Type::parameters) else {
            return Vec::new();
        };
        let bound = self.type_arguments(parameters, arguments);
        (parameters.iter().zip(arguments))
            .filter(|(parameter, argument)| {
                matches!(parameter, Type::Mut(..)) && argument.value.ty.holds_function()
            })
            .filter_map(|(parameter, argument)| {
                let mut held = self.ty(&argument.value);
                bound.raise_in(&mut held, parameter);
                self.changed_root(&argument.value, held)
            })
            .collect()
    }

    fn changed_root(&self, place: &TypedExpr, held: Type) -> Option<(BindingId, Type)> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some((*binding, held)),
            TypedExprKind::Borrow(_, lent) => self.changed_root(lent, held),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let mut changed = self.ty(owner);
                (self.closures.parts).raise_from_field(&mut changed, label, &held);
                self.changed_root(owner, changed)
            }
            _ => None,
        }
    }

    fn type_arguments(
        &self,
        parameters: &[Type],
        arguments: &[TypedArgument],
    ) -> HeldTypeArguments {
        let mut bound = HeldTypeArguments::default();
        for (parameter, argument) in parameters.iter().zip(arguments) {
            if argument.value.ty.holds_function() {
                bound.bind(parameter, &self.ty(&argument.value));
            }
        }
        bound
    }

    fn raise_from_control(&self, held: &mut Type, control: &TypedControl) {
        match control {
            TypedControl::Block(block) => self.raise_from_block(held, block),
            TypedControl::If(_, then, otherwise) => {
                self.raise_from(held, then);
                self.raise_from(held, otherwise);
            }
            TypedControl::Match(matched) => {
                for arm in &matched.arms {
                    self.raise_from_block(held, &arm.body);
                }
            }
        }
    }

    fn raise_from_block(&self, held: &mut Type, block: &TypedBlock) {
        if let Some(value) = block.tail() {
            self.raise_from(held, value);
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
            (self.closures.parts).raise_from_field(held, label, &self.ty(value));
        }
    }
}
