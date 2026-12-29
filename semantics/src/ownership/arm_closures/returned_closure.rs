use rustc_hash::FxHashMap;

use super::type_argument::TypeArgument;
use crate::core::BindingId;
use crate::types::GenericId;

pub struct ReturnedClosure<Function> {
    function: BindingId,
    type_arguments: FxHashMap<GenericId, TypeArgument>,
    passed: Vec<Option<Function>>,
}

impl<Function> ReturnedClosure<Function> {
    pub fn new(
        function: BindingId,
        type_arguments: FxHashMap<GenericId, TypeArgument>,
        passed: Vec<Option<Function>>,
    ) -> Self {
        Self {
            function,
            type_arguments,
            passed,
        }
    }

    pub fn function(&self) -> BindingId {
        self.function
    }

    pub fn is_distinct_from(
        &self,
        other: &Self,
        mut conflict: impl FnMut(&Function, &Function) -> bool,
    ) -> bool {
        self.function != other.function
            || self.has_another_type_argument_than(other)
            || (self.passed.iter().zip(&other.passed))
                .filter_map(|(passed, other)| passed.as_ref().zip(other.as_ref()))
                .any(|(passed, other)| conflict(passed, other))
    }

    fn has_another_type_argument_than(&self, other: &Self) -> bool {
        self.type_arguments.iter().any(|(generic, argument)| {
            (other.type_arguments.get(generic))
                .is_some_and(|other| argument.surely_differs_from(other))
        })
    }
}
