use crate::core::BindingId;
use crate::types::function_uses::StructPassage;
use crate::types::pinning::GivenType;
use crate::types::ty::Type;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct PassedStruct {
    pub(super) owner: BindingId,
    pub(super) arguments: Vec<Type>,
    pub(super) passed_by: StructPassage,
}

impl PassedStruct {
    pub(super) fn passing_on(&self, field: &Type) -> GivenType {
        GivenType::by_caller(self.passed_by.enclosing, field)
    }
}
