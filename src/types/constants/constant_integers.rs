use rustc_hash::FxHashMap;

use super::ConstantInteger;
use crate::core::BindingId;

#[derive(Default)]
pub struct ConstantIntegers {
    definitions: FxHashMap<BindingId, ConstantInteger>,
}

impl ConstantIntegers {
    pub fn of(&self, definition: BindingId) -> ConstantInteger {
        self.definitions
            .get(&definition)
            .copied()
            .unwrap_or(ConstantInteger::Unknown)
    }

    pub(super) fn settle(&mut self, definition: BindingId, integer: ConstantInteger) {
        self.definitions.insert(definition, integer);
    }
}
