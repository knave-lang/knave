use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;

pub struct HiddenReferences {
    count: usize,
}

impl HiddenReferences {
    pub fn new(count: usize) -> Self {
        Self { count }
    }

    pub fn links_out(&self) -> SlotLinks {
        (0..self.count).fold(SlotMove::STAY.into(), |links: SlotLinks, _| {
            links.then(&Self::out_of_one())
        })
    }

    fn out_of_one() -> SlotLinks {
        SlotLinks::from_iter([SlotMove::ONTO_THE_TOP, SlotMove::TO_THE_REFERENT])
    }
}

#[cfg(test)]
mod tests {
    use super::HiddenReferences;
    use crate::ownership::loan_slots::{Slot, SlotStep};

    #[test]
    fn a_hidden_reference_keeps_its_loan_and_what_outlives_it_at_the_top() {
        let links = HiddenReferences::new(1).links_out();
        let half = Slot::TOP.step(SlotStep::Argument(1));
        let half_behind_the_reference = Slot::REFERENT.step(SlotStep::Argument(1));
        assert!(links.carry(Slot::TOP).eq([Slot::TOP]));
        assert!(links.carry(half_behind_the_reference).eq([Slot::TOP, half]));
    }

    #[test]
    fn a_value_with_no_hidden_reference_keeps_its_slots() {
        let links = HiddenReferences::new(0).links_out();
        let half = Slot::REFERENT.step(SlotStep::Argument(1));
        assert!(links.carry(half).eq([half]));
    }
}
