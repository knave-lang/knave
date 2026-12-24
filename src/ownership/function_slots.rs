use std::rc::Rc;

use super::problems::FunctionStorage;
use super::slots::DeclaredSlots;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::TypedProgram;

#[derive(Clone)]
pub(super) struct FunctionSlot {
    pub(super) storage: FunctionStorage,
    pub(super) declared: Span,
}

pub(super) struct FunctionSlots<'p> {
    declared: DeclaredSlots<'p>,
}

impl<'p> FunctionSlots<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            declared: DeclaredSlots::new(program),
        }
    }

    pub(super) fn field(&self, owner: BindingId, label: &FieldLabel) -> Option<FunctionSlot> {
        let slot = self.declared.field(owner, label)?;
        if !slot.declared.holds_function() {
            return None;
        }
        Some(FunctionSlot {
            storage: FunctionStorage::Field(Rc::clone(slot.name)),
            declared: slot.function_span,
        })
    }

    pub(super) fn payload(&self, variant: BindingId, position: usize) -> Option<FunctionSlot> {
        let slot = self.declared.payload(variant, position)?;
        if !slot.declared.holds_function() {
            return None;
        }
        Some(FunctionSlot {
            storage: FunctionStorage::Payload(Rc::clone(slot.name)),
            declared: slot.function_span,
        })
    }
}
