use rustc_hash::FxHashMap;

use super::function_slot::FunctionSlot;
use super::hidden_parts::HiddenParts;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotSource, TypeReach};
use super::slot_signature::SlotSignature;
use super::slot_type::SlotType;
use super::slot_view::SlotView;
use super::written_value::WrittenValue;
use crate::types::{GenericBinding, GenericId, PassedCall, Type, TypedExpr};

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
            _ => ty.map_parts(|part| self.open(part)),
        }
    }

    pub(super) fn holding(&mut self, ty: &Type, held: SlotType) -> Type {
        match ty {
            Type::Function(..) => self.function(held, None),
            _ => ty.map_parts(|part| self.holding(part, SlotType::Pointer)),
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

    pub(super) fn signature_of(
        &mut self,
        called: &Type,
        call: &PassedCall,
        result: &Type,
    ) -> SlotSignature {
        let declared = &call.callee.ty;
        self.known_signature(called)
            .or_else(|| self.signature(declared, declared, &HiddenParts::default()))
            .unwrap_or_else(|| self.open_signature(call, result))
    }

    fn known_signature(&self, called: &Type) -> Option<SlotSignature> {
        let Type::Var(slot) = called else {
            return None;
        };
        let known = self.slots.get(*slot).signature.as_ref();
        let (parameters, result) = SlotSignature::parts_of(known?)?;
        Some(SlotSignature {
            parameters: parameters.to_vec(),
            result: result.clone(),
        })
    }

    fn open_signature(&mut self, call: &PassedCall, result: &Type) -> SlotSignature {
        SlotSignature {
            parameters: (call.arguments.iter())
                .map(|argument| self.open(&argument.value.ty))
                .collect(),
            result: self.open(result),
        }
    }

    pub(super) fn signature(
        &mut self,
        declared: &Type,
        used: &Type,
        hidden: &HiddenParts,
    ) -> Option<SlotSignature> {
        let (parameters, result) = SlotSignature::parts_of(declared)?;
        let bound = (GenericBinding::of(declared, used).into_bound().into_iter())
            .map(|(generic, ty)| {
                let shape = if hidden.written_generics.contains(&generic) {
                    self.holding(&ty, SlotType::Pointer)
                } else {
                    self.open(&ty)
                };
                (generic, shape)
            })
            .collect();
        let signature = SlotSignature {
            parameters: (parameters.iter())
                .map(|parameter| self.parameter(parameter, &bound))
                .collect(),
            result: self.written(result, &bound, hidden.result),
        };
        if hidden.result != SlotType::Pointer {
            self.keep_origin(&signature, &hidden.parameters);
        }
        Some(signature)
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
            signature: Some(signature.into_type()),
            ..FunctionSlot::of_any_function()
        }))
    }

    fn written(&mut self, ty: &Type, bound: &FxHashMap<GenericId, Type>, held: SlotType) -> Type {
        match ty {
            Type::Generic(generic) => bound.get(generic).unwrap_or(ty).clone(),
            Type::Function(..) => self.function(held, None),
            _ => ty.map_parts(|part| self.written(part, bound, held)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SlotShapes;
    use crate::emit::function_slots::slot_arena::SlotArena;
    use crate::emit::function_slots::slot_signature::SlotSignature;
    use crate::emit::test_program::TestProgram;
    use crate::types::{PassedCall, Type, TypedExpr};

    struct CallFixture {
        program: TestProgram,
        slots: SlotArena,
    }

    impl CallFixture {
        const SOURCE: &str = "
            (defn seven () 7)
            (defn keep ((action (fn () int))) action)
            (defn main () (local kept (keep seven)) (println (kept)))";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
                slots: SlotArena::default(),
            }
        }

        fn signature_through(&mut self, callee_type: impl Fn(Type) -> Type) -> SlotSignature {
            let call = self.program.last_let_value("main");
            let named = TestProgram::callee(call);
            let callee = TypedExpr {
                ty: callee_type(named.ty.clone()),
                ..named.clone()
            };
            let passed = PassedCall {
                callee: &callee,
                arguments: TestProgram::arguments(call),
            };
            SlotShapes::new(&mut self.slots).signature_of(&Type::unit(), &passed, &call.ty)
        }

        fn is_filled(&self, shape: &Type) -> bool {
            match shape {
                Type::Var(slot) => !self.slots.get(*slot).entries.is_empty(),
                _ => panic!("the shape is a slot"),
            }
        }
    }

    #[test]
    fn a_callee_behind_two_borrows_keeps_its_signature() {
        let mut fixture = CallFixture::new();
        let signature = fixture.signature_through(|ty| Type::shared(Type::mutable(ty)));
        assert_eq!(signature.parameters.len(), 1);
        assert!(fixture.is_filled(&signature.result));
    }

    #[test]
    fn a_callee_of_an_unknown_signature_takes_open_slots() {
        let mut fixture = CallFixture::new();
        let signature = fixture.signature_through(|_| Type::unit());
        assert_eq!(signature.parameters.len(), 1);
        assert!(!fixture.is_filled(&signature.parameters[0]));
        assert!(!fixture.is_filled(&signature.result));
    }
}
