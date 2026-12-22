use rustc_hash::FxHashMap;

use super::callee_hold::CalleeHold;
use super::function_slot::FunctionSlot;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotSource, TypeReach};
use super::slot_signature::SlotSignature;
use super::slot_type::SlotType;
use super::slot_view::SlotView;
use super::type_parts::TypeParts;
use super::written_value::WrittenValue;
use crate::core::BindingId;
use crate::types::{GenericBinding, GenericId, Type, TypedExpr};

pub(super) struct SlotShapes<'s> {
    slots: &'s mut SlotArena,
}

impl<'s> SlotShapes<'s> {
    pub(super) fn new(slots: &'s mut SlotArena) -> Self {
        Self { slots }
    }

    pub(super) fn open(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Function(..) => Type::Var(self.slots.add(FunctionSlot::default())),
            _ => TypeParts::changed(ty, |part| self.open(part)),
        }
    }

    pub(super) fn holding(&mut self, ty: &Type, held: SlotType) -> Type {
        match ty {
            Type::Function(..) => self.function(held, None),
            _ => TypeParts::changed(ty, |part| self.holding(part, SlotType::Pointer)),
        }
    }

    pub(super) fn function(&mut self, held: SlotType, signature: Option<SlotSignature>) -> Type {
        let slot = self.slots.add(FunctionSlot {
            signature: signature.map(SlotSignature::into_type),
            ..FunctionSlot::default()
        });
        (self.slots).enter(slot, SlotSource::Known(held), TypeReach::Open);
        Type::Var(slot)
    }

    pub(super) fn value(&mut self, holder: Type, written: &TypedExpr) -> Type {
        let Type::Var(slot) = holder else {
            return holder;
        };
        let value = FunctionSlot {
            written_at: Some(WrittenValue::of(written)),
            holder: Some(slot),
            signature: self.slots.get(slot).signature.clone(),
            origin: self.slots.get(slot).origin.clone(),
            ..FunctionSlot::default()
        };
        let value = self.slots.add(value);
        (self.slots).enter(value, SlotSource::Slot(slot), TypeReach::Open);
        Type::Var(value)
    }

    pub(super) fn signature_of(&mut self, callee: &Type, ty: &Type) -> Option<SlotSignature> {
        if let Type::Var(slot) = callee
            && let Some(Type::Function(_, parameters, result)) = &self.slots.get(*slot).signature
        {
            return Some(SlotSignature {
                parameters: parameters.clone(),
                result: result.as_ref().clone(),
            });
        }
        self.signature(ty, ty, &CalleeHold::hiding(Vec::new()))
    }

    pub(super) fn signature(
        &mut self,
        declared: &Type,
        used: &Type,
        hold: &CalleeHold,
    ) -> Option<SlotSignature> {
        let Type::Function(_, parameters, result) = declared else {
            return None;
        };
        let bound = (GenericBinding::of(declared, used).into_bound().into_iter())
            .map(|(generic, ty)| (generic, self.open(&ty)))
            .collect();
        let signature = SlotSignature {
            parameters: (parameters.iter().enumerate())
                .map(|(position, parameter)| {
                    if hold.pointer_params.contains(&position) {
                        self.pointer(hold.pointer_of)
                    } else {
                        self.parameter(parameter, &bound)
                    }
                })
                .collect(),
            result: self.written(result, &bound, hold.result),
        };
        self.keep_origin(&signature, &hold.hidden_params);
        Some(signature)
    }

    fn pointer(&mut self, pointer_of: Option<BindingId>) -> Type {
        let slot = self.slots.add(FunctionSlot {
            pointer_of: pointer_of.into_iter().collect(),
            ..FunctionSlot::default()
        });
        (self.slots).enter(slot, SlotSource::Known(SlotType::Pointer), TypeReach::Open);
        Type::Var(slot)
    }

    fn keep_origin(&mut self, signature: &SlotSignature, hidden_params: &[usize]) {
        let arguments: Vec<Type> = (hidden_params.iter())
            .map(|position| signature.parameters[*position].clone())
            .collect();
        for slot in SlotView::slots_in(&signature.result) {
            let slot = self.slots.get_mut(slot);
            slot.origin = (!slot.entries.is_empty()).then(|| arguments.clone());
        }
    }

    fn parameter(&mut self, ty: &Type, bound: &FxHashMap<GenericId, Type>) -> Type {
        let Type::Function(_, parameters, result) = ty else {
            return self.written(ty, bound, SlotType::Pointer);
        };
        let signature = SlotSignature {
            parameters: (parameters.iter())
                .map(|part| self.written(part, bound, SlotType::Pointer))
                .collect(),
            result: self.written(result, bound, SlotType::Captured),
        };
        Type::Var(self.slots.add(FunctionSlot {
            takes_any: true,
            signature: Some(signature.into_type()),
            ..FunctionSlot::default()
        }))
    }

    fn written(&mut self, ty: &Type, bound: &FxHashMap<GenericId, Type>, held: SlotType) -> Type {
        match ty {
            Type::Generic(generic) => bound.get(generic).unwrap_or(ty).clone(),
            Type::Function(..) => self.function(held, None),
            _ => TypeParts::changed(ty, |part| self.written(part, bound, held)),
        }
    }
}
