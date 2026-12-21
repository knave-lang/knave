use rustc_hash::FxHashMap;

use super::display::TypeDisplay;
use super::ty::{Scheme, Type};
use crate::core::BindingId;

pub struct ParameterBorrows<'a> {
    display: TypeDisplay<'a>,
    parameters: &'a FxHashMap<BindingId, Vec<Type>>,
}

impl<'a> ParameterBorrows<'a> {
    pub(super) fn new(
        display: TypeDisplay<'a>,
        parameters: &'a FxHashMap<BindingId, Vec<Type>>,
    ) -> Self {
        Self {
            display,
            parameters,
        }
    }

    pub(super) fn parameters_of(&self, function: BindingId) -> Option<&[Type]> {
        self.parameters.get(&function).map(Vec::as_slice)
    }

    pub(super) fn show(&self, scheme: &Scheme) -> String {
        self.display.scheme(scheme)
    }
}
