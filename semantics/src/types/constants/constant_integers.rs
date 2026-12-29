use rustc_hash::FxHashMap;

use super::ConstantInteger;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub struct ConstantIntegers {
    definitions: FxHashMap<BindingId, ConstantInteger>,
    problems: Diagnostics,
}

impl ConstantIntegers {
    pub fn of(&self, definition: BindingId) -> ConstantInteger {
        self.definitions
            .get(&definition)
            .copied()
            .unwrap_or(ConstantInteger::Unknown)
    }

    pub fn problems(&self) -> &Diagnostics {
        &self.problems
    }

    pub(super) fn settle(&mut self, definition: BindingId, integer: ConstantInteger) {
        self.definitions.insert(definition, integer);
    }

    pub(super) fn report(&mut self, problem: Diagnostic) {
        self.problems.push(problem);
    }
}
