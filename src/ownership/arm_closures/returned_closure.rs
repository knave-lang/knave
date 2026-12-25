use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{GenericId, Type};

pub struct ReturnedClosure<Function> {
    function: BindingId,
    type_arguments: FxHashMap<GenericId, Type>,
    passed: Vec<Option<Function>>,
}

impl<Function> ReturnedClosure<Function> {
    pub fn new(
        function: BindingId,
        type_arguments: FxHashMap<GenericId, Type>,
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
            || self.type_arguments != other.type_arguments
            || (self.passed.iter().zip(&other.passed))
                .filter_map(|(passed, other)| passed.as_ref().zip(other.as_ref()))
                .any(|(passed, other)| conflict(passed, other))
    }
}
