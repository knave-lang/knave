use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::function_types::FunctionTypes;
use super::type_arguments::TypeArguments;
use super::types::RustTypes;
use super::untyped::OpenFunction;
use crate::types::GenericId;

pub(super) struct OpenInstantiation {
    function: Rc<OpenFunction>,
    parameters: FxHashSet<GenericId>,
    function_types: FunctionTypes,
}

impl OpenInstantiation {
    pub(super) fn new(
        function: Rc<OpenFunction>,
        parameters: FxHashSet<GenericId>,
        function_types: FunctionTypes,
    ) -> Self {
        Self {
            function,
            parameters,
            function_types,
        }
    }

    pub(super) fn parameters(&self) -> impl Iterator<Item = GenericId> {
        self.parameters.iter().copied()
    }

    pub(super) fn written(&self, types: &TypeArguments) -> Option<String> {
        let arguments: Vec<String> = (self.function.scheme().params.iter())
            .map(|param| {
                (self.parameters.contains(&param.id))
                    .then(|| types.nameable_type(&param.name, self.function_types))
                    .flatten()
                    .map_or_else(|| RustTypes::INFERRED.to_string(), |rust| rust.text())
            })
            .collect();
        let settles = (arguments.iter()).any(|argument| argument != RustTypes::INFERRED);
        settles.then(|| arguments.join(", "))
    }
}
