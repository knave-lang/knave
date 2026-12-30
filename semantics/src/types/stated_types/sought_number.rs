use rustc_hash::FxHashMap;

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

    pub(super) fn parameter_with(&self, number: &Type) -> Type {
        let replacement = FxHashMap::from_iter([(self.generic, number.clone())]);
        self.parameter.substitute(&replacement)
    }
}
