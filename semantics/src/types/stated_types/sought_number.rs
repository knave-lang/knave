use crate::types::ty::{GenericId, Type};

#[derive(Clone, Copy)]
pub struct SoughtNumber<'t> {
    parameter: &'t Type,
    generic: GenericId,
}

impl<'t> SoughtNumber<'t> {
    pub fn new(parameter: &'t Type, generic: GenericId) -> Self {
        Self { parameter, generic }
    }

    pub fn is_in_the_parameter(&self) -> bool {
        self.parameter.mentions(self.generic)
    }

    pub(super) fn parameter(&self) -> &'t Type {
        self.parameter
    }

    pub(super) fn number(&self) -> Type {
        Type::Generic(self.generic)
    }
}
