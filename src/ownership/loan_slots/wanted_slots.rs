use super::slot::Slot;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedSlots {
    slots: Vec<Slot>,
}

impl WantedSlots {
    pub fn all() -> Self {
        Self {
            slots: vec![Slot::ANYWHERE],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn take_the_reference(&self) -> bool {
        self.slots
            .iter()
            .any(|slot| Slot::TOP.within(*slot).is_some())
    }

    pub fn take_the_reference_and_all_beneath(&self) -> bool {
        self.take_the_reference() && !self.name_a_part_beneath()
    }

    fn name_a_part_beneath(&self) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.is_exact() && *slot != Slot::TOP)
    }

    pub fn name_the_reference_alone(&self) -> bool {
        self.slots.contains(&Slot::TOP) && !self.name_a_part_of_a_wanted_slot()
    }

    fn name_a_part_of_a_wanted_slot(&self) -> bool {
        (self.slots.iter()).any(|part| {
            part.is_exact() && (self.slots.iter()).any(|whole| Self::is_a_part_of(*part, *whole))
        })
    }

    fn is_a_part_of(part: Slot, whole: Slot) -> bool {
        !whole.is_exact() && part.path() != whole.path() && part.within(whole).is_some()
    }

    pub fn reaching(&self, links: &SlotLinks) -> Self {
        let sources = links.reversed();
        Self {
            slots: self
                .slots
                .iter()
                .flat_map(|slot| sources.carry(*slot))
                .collect(),
        }
    }

    pub fn of_the_referent(&self) -> Self {
        if self.take_the_reference() {
            return Self::all();
        }
        self.reaching(&SlotLinks::from_iter([SlotMove::INTO_A_REFERENCE]))
    }
}

#[cfg(test)]
mod tests {
    use super::WantedSlots;
    use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove, SlotPath, SlotStep};

    struct WantedFixture;

    impl WantedFixture {
        fn second_half() -> Slot {
            Slot::TOP.step(SlotStep::Argument(1))
        }

        fn half_of_a_borrowed_pair() -> WantedSlots {
            let half = Self::second_half().under(SlotPath::REFERENT);
            WantedSlots::all().reaching(&SlotLinks::from_iter([SlotMove::subtree(half, Slot::TOP)]))
        }
    }

    #[test]
    fn a_wanted_half_behind_a_reference_leaves_the_reference() {
        let wanted = WantedFixture::half_of_a_borrowed_pair();
        assert!(!wanted.take_the_reference());
        let from_second =
            SlotLinks::from_iter([SlotMove::subtree(Slot::TOP, WantedFixture::second_half())]);
        let from_other = SlotLinks::from_iter([SlotMove::subtree(
            Slot::TOP,
            Slot::TOP.step(SlotStep::Argument(0)),
        )]);
        let pair = wanted.of_the_referent();
        assert_eq!(pair.reaching(&from_second), WantedSlots::all());
        assert!(pair.reaching(&from_other).is_empty());
    }

    #[test]
    fn a_kept_reference_keeps_all_that_its_referent_holds() {
        assert!(WantedSlots::all().take_the_reference());
        assert_eq!(WantedSlots::all().of_the_referent(), WantedSlots::all());
    }
}
