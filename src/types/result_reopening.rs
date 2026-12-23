use super::ty::{Type, TypeVar};
use crate::core::{BindingId, PrimitiveType};

#[derive(Clone, Copy)]
pub struct DefaultedResult {
    pub function: BindingId,
    pub default: PrimitiveType,
}

pub(super) trait ResultReopening {
    fn reopen_defaulted_result(&mut self, function_type: Type, function: BindingId) -> Type;

    fn note_defaulted_result(&mut self, var: TypeVar, result: DefaultedResult);

    fn defaulted_result(&self, var: TypeVar) -> Option<DefaultedResult>;
}
