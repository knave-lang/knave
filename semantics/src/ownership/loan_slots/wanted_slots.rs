use super::slot::Slot;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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
        part.path() != whole.path() && part.within(whole).is_some()
    }

    pub fn reaching(&self, links: &SlotLinks) -> Self {
        let sources = links.reversed();
        (self.slots.iter())
            .flat_map(|slot| sources.carry(*slot))
            .collect()
    }

    pub fn of_the_referent(&self) -> Self {
        if self.take_the_reference() {
            return Self::all();
        }
        self.reaching(&SlotLinks::from_iter([SlotMove::INTO_A_REFERENCE]))
    }
}

impl FromIterator<Slot> for WantedSlots {
    fn from_iter<T: IntoIterator<Item = Slot>>(slots: T) -> Self {
        let mut slots = Vec::from_iter(slots);
        slots.sort_unstable();
        slots.dedup();
        Self { slots }
    }
}

#[cfg(test)]
mod tests {
    use super::WantedSlots;
    use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove, SlotPath, SlotStep};

    struct WantedFixture;

    impl WantedFixture {
        fn first_half() -> Slot {
            Slot::TOP.step(SlotStep::Argument(0))
        }

        fn second_half() -> Slot {
            Slot::TOP.step(SlotStep::Argument(1))
        }

        fn from_each_half_to_both() -> SlotLinks {
            let halves = [Self::first_half(), Self::second_half()];
            (halves.into_iter())
                .flat_map(|from| halves.map(|to| SlotMove::subtree(from, to)))
                .collect()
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
        let from_other =
            SlotLinks::from_iter([SlotMove::subtree(Slot::TOP, WantedFixture::first_half())]);
        let pair = wanted.of_the_referent();
        assert_eq!(pair.reaching(&from_second), WantedSlots::all());
        assert!(pair.reaching(&from_other).is_empty());
    }

    #[test]
    fn a_kept_reference_keeps_all_that_its_referent_holds() {
        assert!(WantedSlots::all().take_the_reference());
        assert_eq!(WantedSlots::all().of_the_referent(), WantedSlots::all());
    }

    #[test]
    fn a_half_that_reaches_both_halves_many_times_stays_two_slots() {
        let links = WantedFixture::from_each_half_to_both();
        let first = WantedSlots::from_iter([WantedFixture::first_half()]);
        let wanted = (0..4).fold(first, |wanted, _| wanted.reaching(&links));
        assert_eq!(
            wanted.slots,
            [WantedFixture::first_half(), WantedFixture::second_half()]
        );
    }

    #[test]
    fn slots_collected_in_two_orders_are_equal() {
        let halves = [WantedFixture::first_half(), WantedFixture::second_half()];
        let collected = WantedSlots::from_iter(halves);
        assert_eq!(collected, halves.into_iter().rev().collect());
    }
}
