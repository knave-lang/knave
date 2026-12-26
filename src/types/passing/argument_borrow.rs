use super::ParamMode;
use crate::types::typed::{Borrow, TypedArgument};

pub struct ArgumentBorrow<'a> {
    argument: &'a TypedArgument,
}

impl<'a> ArgumentBorrow<'a> {
    pub fn new(argument: &'a TypedArgument) -> Self {
        Self { argument }
    }

    pub fn is_changed_by_a_mut_parameter(&self) -> bool {
        (self.argument).lends_field_place_to(Some(ParamMode::Mut)) || !self.is_decided()
    }

    pub fn is_decided(&self) -> bool {
        matches!(self.argument.borrow, Borrow::Passthrough | Borrow::Deref(_))
            || self.argument.value.ty.is_reference()
    }
}
