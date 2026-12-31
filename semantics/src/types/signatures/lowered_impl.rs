use crate::core::BindingId;
use crate::types::ty::{GenericParam, Type};

pub(in crate::types) struct LoweredImpl {
    implementor: Type,
    params: Vec<GenericParam>,
    associated: Vec<(BindingId, Type)>,
}

impl LoweredImpl {
    pub(in crate::types) fn new(
        implementor: Type,
        params: Vec<GenericParam>,
        associated: Vec<(BindingId, Type)>,
    ) -> Self {
        Self {
            implementor,
            params,
            associated,
        }
    }

    pub(in crate::types) fn implementor(&self) -> &Type {
        &self.implementor
    }

    pub(in crate::types) fn into_parts(self) -> (Type, Vec<GenericParam>, Vec<(BindingId, Type)>) {
        (self.implementor, self.params, self.associated)
    }
}
