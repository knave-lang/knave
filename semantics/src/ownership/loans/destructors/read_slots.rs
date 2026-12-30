use crate::ownership::loan_slots::Slot;

#[derive(Default)]
pub struct ReadSlots {
    read: Vec<Slot>,
    leave_none_unread: bool,
}

impl ReadSlots {
    pub fn among(every: impl IntoIterator<Item = Slot>, read: Vec<Slot>) -> Self {
        let leave_none_unread = (every.into_iter()).all(|slot| Self::hold(&read, slot));
        Self {
            read,
            leave_none_unread,
        }
    }

    pub fn include(&self, slot: Slot) -> bool {
        self.leave_none_unread || (slot.is_exact() && Self::hold(&self.read, slot))
    }

    fn hold(read: &[Slot], slot: Slot) -> bool {
        read.iter().any(|region| slot.within(*region).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::ReadSlots;
    use crate::ownership::loan_slots::{Slot, SlotStep};

    struct SlotFixture;

    impl SlotFixture {
        fn argument(index: usize) -> Slot {
            Slot::TOP.step(SlotStep::Argument(index))
        }

        fn first_of_two() -> ReadSlots {
            let every = [Self::argument(0), Self::argument(1)];
            ReadSlots::among(every, vec![Self::argument(0)])
        }
    }

    #[test]
    fn a_slot_that_a_destructor_reads_is_included() {
        assert!(SlotFixture::first_of_two().include(SlotFixture::argument(0)));
    }

    #[test]
    fn a_slot_that_no_destructor_reads_is_left_out() {
        assert!(!SlotFixture::first_of_two().include(SlotFixture::argument(1)));
    }

    #[test]
    fn an_unknown_slot_is_left_out_beside_an_unread_slot() {
        assert!(!SlotFixture::first_of_two().include(Slot::ANYWHERE));
    }

    #[test]
    fn an_unknown_slot_is_included_where_every_slot_is_read() {
        let first = SlotFixture::argument(0);
        assert!(ReadSlots::among([first], vec![first]).include(Slot::ANYWHERE));
    }
}
