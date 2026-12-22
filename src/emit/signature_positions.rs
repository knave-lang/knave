use super::function_pointers::FunctionPointers;
use super::types::TypePosition;
use crate::core::BindingId;

pub(super) struct SignaturePositions<'a> {
    pointers: &'a FunctionPointers,
    function: BindingId,
}

impl<'a> SignaturePositions<'a> {
    pub(super) fn new(pointers: &'a FunctionPointers, function: BindingId) -> Self {
        Self { pointers, function }
    }

    pub(super) fn parameter(&self, param: BindingId) -> TypePosition {
        if self.pointers.taken_by(self.function, param) {
            TypePosition::Value
        } else {
            TypePosition::Signature
        }
    }

    pub(super) fn result(&self, hidden: TypePosition) -> TypePosition {
        if self.pointers.returned_by(self.function) {
            TypePosition::Value
        } else {
            hidden
        }
    }
}
