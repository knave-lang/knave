use super::holdings::Holdings;
use super::lost_slots::LostSlots;

pub struct SiblingHoldings;

impl SiblingHoldings {
    pub fn merged(first: Holdings, second: Holdings) -> Holdings {
        let (lost_first, lost_second): (&LostSlots, &LostSlots) = (first.as_ref(), second.as_ref());
        if lost_first.is_empty() && lost_second.is_empty() {
            return first.merged(second);
        }
        let into_first = second.clone().moved(&lost_first.links_from_anywhere());
        let into_second = first.clone().moved(&lost_second.links_from_anywhere());
        (first.merged(second))
            .merged(into_first)
            .merged(into_second)
    }
}

#[cfg(test)]
mod tests {
    use super::SiblingHoldings;
    use crate::ownership::loan_slots::{Slot, SlotMove, SlotPath, SlotStep};
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::lost_slots::LostSlots;

    struct PairFixture;

    impl PairFixture {
        const KNOWN: LoanId = LoanId::new(1);

        fn half(index: usize) -> SlotPath {
            Slot::TOP.step(SlotStep::Argument(index)).path()
        }

        fn known() -> Holdings {
            Self::placed(Holdings::from(Self::KNOWN), 0)
        }

        fn lost() -> Holdings {
            Self::placed(Holdings::from(LostSlots::everywhere()), 1)
        }

        fn placed(held: Holdings, half: usize) -> Holdings {
            held.moved(&SlotMove::subtree(SlotPath::TOP, Self::half(half)).into())
        }

        fn loans_of_half(pair: Holdings, half: usize) -> Vec<LoanId> {
            let read = pair.moved(&SlotMove::subtree(Self::half(half), SlotPath::TOP).into());
            read.loans().map(|(_, loan)| loan).collect()
        }
    }

    #[test]
    fn a_lost_half_may_hold_the_loans_of_the_half_beside_it() {
        for pair in [
            SiblingHoldings::merged(PairFixture::known(), PairFixture::lost()),
            SiblingHoldings::merged(PairFixture::lost(), PairFixture::known()),
        ] {
            assert_eq!(PairFixture::loans_of_half(pair, 1), [PairFixture::KNOWN]);
        }
    }

    #[test]
    fn a_half_with_known_loans_takes_none_from_the_half_beside_it() {
        let beside = PairFixture::placed(Holdings::from(LoanId::new(2)), 1);
        let pair = SiblingHoldings::merged(PairFixture::known(), beside);
        assert_eq!(PairFixture::loans_of_half(pair, 1), [LoanId::new(2)]);
    }
}
