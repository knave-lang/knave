use std::cell::OnceCell;
use std::rc::Rc;

use super::function_links::PassedFunctions;
use super::function_turns::FunctionTurns;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_origin::TypeSlot;
use super::type_slots::TypeSlots;
use crate::types::Type;

pub struct FunctionFlows<'t, 'p> {
    parameters: Rc<[&'t Type]>,
    slots: TypeSlots<'p>,
    turns: OnceCell<FunctionTurns<'t>>,
    follow_a_function: bool,
}

impl<'t, 'p> FunctionFlows<'t, 'p> {
    pub fn through_unknown(parameters: Rc<[&'t Type]>, slots: TypeSlots<'p>) -> Self {
        Self {
            parameters,
            slots,
            turns: OnceCell::new(),
            follow_a_function: false,
        }
    }

    pub fn through(self, passed: &PassedFunctions) -> Self {
        let turns = FunctionTurns::of(&self.parameters, passed, self.slots);
        Self {
            turns: OnceCell::from(turns),
            follow_a_function: passed.follow_a_function(),
            ..self
        }
    }

    pub fn untied_links(&self) -> SlotLinks {
        if self.follow_a_function {
            SlotLinks::default()
        } else {
            SlotLinks::everywhere()
        }
    }

    pub fn move_through_unknown(
        &self,
        source: &TypeSlot<'t>,
        target: &TypeSlot<'t>,
    ) -> Option<SlotMove> {
        if self.follow_a_function || self.turns().are_none() {
            return None;
        }
        let is_turned = !self.turns().links(source, target).is_empty();
        is_turned.then(|| SlotMove::scattered(source.region(), target.slot.path()))
    }

    pub fn links_through_followed(
        &self,
        source: &TypeSlot<'t>,
        target: &TypeSlot<'t>,
    ) -> SlotLinks {
        if self.follow_a_function {
            self.turns().links(source, target)
        } else {
            SlotLinks::default()
        }
    }

    pub fn links_from_a_result(&self, given: &[TypeSlot<'t>], target: &TypeSlot<'t>) -> SlotLinks {
        self.turns().links_from_a_result(given, target)
    }

    fn turns(&self) -> &FunctionTurns<'t> {
        self.turns.get_or_init(|| {
            FunctionTurns::of(&self.parameters, &PassedFunctions::default(), self.slots)
        })
    }
}
