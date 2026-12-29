use super::released_parameters::ReleasedParameters;
use crate::ownership::function_value::FunctionParts;
use crate::types::{Pipelines, TypeDeclarations};

pub(super) struct FunctionResults<'a> {
    types: &'a TypeDeclarations,
    released: ReleasedParameters,
}

impl<'a> FunctionResults<'a> {
    pub(super) fn new(types: &'a TypeDeclarations, released: ReleasedParameters) -> Self {
        Self { types, released }
    }

    pub(super) fn may_hold_the_text_of(&self, function: &FunctionParts) -> bool {
        function.may_return_a_borrow(self.types)
            || (function.result().holds_function() && self.may_hold_a_parameter_of(function))
    }

    pub(super) fn may_hold_a_parameter_of(&self, function: &FunctionParts) -> bool {
        function.may_return_a_borrow(self.types)
            || (self.released).may_leave_a_borrow_in_the_result_of(function, self.types)
    }

    pub(super) fn are_writable_for(&self, function: &FunctionParts) -> bool {
        let result = function.result();
        let pipelines = Pipelines::new(self.types.rust_types());
        !result.holds_function() && !pipelines.holds_an_iterator(result)
    }
}
