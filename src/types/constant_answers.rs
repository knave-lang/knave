use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::core::BindingId;

#[derive(Default)]
pub struct ConstantAnswers {
    settlements: RefCell<FxHashMap<BindingId, Settlement>>,
}

#[derive(Clone, Copy)]
pub(super) enum Settlement {
    Settling,
    Settled(bool),
}

impl ConstantAnswers {
    const CYCLIC_DEFINITION_IS_CONST: bool = false;

    pub(super) fn answer(&self, binding: BindingId) -> Option<bool> {
        match self.settlements.borrow().get(&binding)? {
            Settlement::Settling => Some(Self::CYCLIC_DEFINITION_IS_CONST),
            Settlement::Settled(answer) => Some(*answer),
        }
    }

    pub(super) fn mark(&self, binding: BindingId, settlement: Settlement) {
        self.settlements.borrow_mut().insert(binding, settlement);
    }
}
