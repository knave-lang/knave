use crate::core::BindingId;
use crate::types::instantiation::{GivenType, StructPassage};
use crate::types::ty::Type;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::types::fields::settlement) struct PassedStruct {
    pub(in crate::types::fields::settlement) owner: BindingId,
    pub(in crate::types::fields::settlement) arguments: Vec<Type>,
    pub(in crate::types::fields::settlement) passed_by: StructPassage,
}

impl PassedStruct {
    pub(in crate::types::fields::settlement) fn passing_on(&self, field: &Type) -> GivenType {
        GivenType::by_caller(self.passed_by.enclosing, field)
    }
}
