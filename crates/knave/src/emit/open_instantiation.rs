use std::rc::Rc;

use super::function_types::FunctionTypes;
use super::result_only_functions::ResultOnlyParameters;
use super::type_arguments::TypeArguments;

pub(super) struct OpenInstantiation {
    parameters: Rc<ResultOnlyParameters>,
    function_types: FunctionTypes,
}

impl OpenInstantiation {
    pub(super) fn new(parameters: Rc<ResultOnlyParameters>, function_types: FunctionTypes) -> Self {
        Self {
            parameters,
            function_types,
        }
    }

    pub(super) fn written(&self, types: &TypeArguments) -> Option<String> {
        self.parameters.written(types, self.function_types)
    }
}
