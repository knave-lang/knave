use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::core::BindingId;

#[derive(Default)]
pub struct ConstantAnswers {
    settlements: RefCell<FxHashMap<BindingId, Settlement>>,
}

#[derive(Clone, Copy)]
enum Settlement {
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

    pub(super) fn begin_settling(&self, binding: BindingId) {
        self.mark(binding, Settlement::Settling);
    }

    pub(super) fn settle_as_const(&self, binding: BindingId) {
        self.mark(binding, Settlement::Settled(true));
    }

    pub(super) fn settle_as_not_const(&self, binding: BindingId) {
        self.mark(binding, Settlement::Settled(false));
    }

    fn mark(&self, binding: BindingId, settlement: Settlement) {
        self.settlements.borrow_mut().insert(binding, settlement);
    }
}

#[cfg(test)]
mod tests {
    use super::ConstantAnswers;
    use crate::core::BindingId;

    const LIMIT: BindingId = BindingId::from_index(0);

    #[test]
    fn a_definition_reached_again_while_it_settles_is_not_const() {
        let answers = ConstantAnswers::default();
        answers.begin_settling(LIMIT);
        assert_eq!(answers.answer(LIMIT), Some(false));
    }

    #[test]
    fn a_settled_definition_keeps_its_answer() {
        let answers = ConstantAnswers::default();
        answers.settle_as_const(LIMIT);
        assert_eq!(answers.answer(LIMIT), Some(true));
        answers.settle_as_not_const(LIMIT);
        assert_eq!(answers.answer(LIMIT), Some(false));
    }
}
