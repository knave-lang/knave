use super::awaiting::AwaitedHoldings;
use super::capture_sets::CaptureSets;
use super::held_value::HeldValue;
use super::kept_captures::KeptCaptures;
use super::known_holdings::KnownHoldings;
use super::loan_id::LoanId;
use super::lost_slots::LostSlots;
use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Holdings {
    known: KnownHoldings,
    awaited: AwaitedHoldings,
    lost: LostSlots,
}

pub struct CaptureLoans {
    pub result_captures: Holdings,
    pub others: Holdings,
}

impl Holdings {
    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        Self {
            known: self.known.narrowed(kept),
            awaited: self.awaited.changed(|awaited| awaited.narrowed(kept)),
            ..self
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        if self.is_empty() && self.known.captures().is_empty() {
            return other;
        }
        self.known.extend(&other.known);
        self.awaited = self.awaited.merged(other.awaited);
        self.lost.extend(&other.lost);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.known.loans().next().is_none()
            && self.known.values().next().is_none()
            && self.lost.is_empty()
            && self.awaited.is_empty()
    }

    pub fn moved(self, links: &SlotLinks) -> Self {
        if self.is_empty() || *links == SlotMove::STAY.into() {
            return self;
        }
        Self {
            known: self.known.moved(links),
            awaited: self.awaited.changed(|awaited| awaited.moved(links)),
            lost: self.lost.moved(links),
        }
    }

    pub fn known(&self) -> &KnownHoldings {
        &self.known
    }

    pub fn awaited(&self) -> &AwaitedHoldings {
        &self.awaited
    }

    pub fn lost(&self) -> &LostSlots {
        &self.lost
    }
}

impl From<KnownHoldings> for Holdings {
    fn from(known: KnownHoldings) -> Self {
        Self {
            known,
            ..Self::default()
        }
    }
}

impl From<AwaitedHoldings> for Holdings {
    fn from(awaited: AwaitedHoldings) -> Self {
        Self {
            awaited,
            ..Self::default()
        }
    }
}

impl From<HeldValue> for Holdings {
    fn from(value: HeldValue) -> Self {
        KnownHoldings::from(value).into()
    }
}

impl From<LostSlots> for Holdings {
    fn from(lost: LostSlots) -> Self {
        Self {
            lost,
            ..Self::default()
        }
    }
}

impl From<CaptureLoans> for Holdings {
    fn from(loans: CaptureLoans) -> Self {
        let result_captures = loans
            .result_captures
            .known
            .loans()
            .map(|(_, loan)| loan)
            .collect();
        let held = loans.result_captures.merged(loans.others);
        let all = held.known.loans().map(|(_, loan)| loan).collect();
        Self {
            known: (held.known).captured_by(CaptureSets::new(all, result_captures)),
            ..held
        }
    }
}

impl From<LoanId> for Holdings {
    fn from(loan: LoanId) -> Self {
        Self::from((Slot::TOP, loan))
    }
}

impl From<(Slot, LoanId)> for Holdings {
    fn from(slotted: (Slot, LoanId)) -> Self {
        KnownHoldings::from(slotted).into()
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptureLoans, Holdings};
    use crate::core::BindingId;
    use crate::ownership::loan_slots::{Slot, SlotMove, SlotPath};
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;

    struct HoldingsFixture;

    impl HoldingsFixture {
        fn layer(holdings: &Holdings, depth: usize) -> Vec<LoanId> {
            holdings
                .known()
                .loans()
                .filter(|(slot, _)| *slot == Self::behind_references(depth))
                .map(|(_, loan)| loan)
                .collect()
        }

        fn behind_references(depth: usize) -> Slot {
            (0..depth).fold(Slot::TOP, |slot, _| slot.under(SlotPath::REFERENT))
        }

        fn values(holdings: &Holdings) -> Vec<HeldValue> {
            holdings.known().values().collect()
        }
    }

    #[test]
    fn a_loan_is_the_top_layer_and_a_value_keeps_its_own_layers() {
        let value = BindingId::from_index(2);
        let merged = Holdings::from(LoanId::Lent(1)).merged(Holdings::from(HeldValue::of(value)));
        assert_eq!(HoldingsFixture::layer(&merged, 0), [LoanId::Lent(1)]);
        assert_eq!(HoldingsFixture::values(&merged), [HeldValue::of(value)]);
    }

    #[test]
    fn the_referent_drops_the_top_layer() {
        let value = BindingId::from_index(2);
        let referent = Holdings::from(LoanId::Lent(1))
            .merged(Holdings::from(HeldValue::of(value)))
            .moved(&SlotMove::TO_THE_REFERENT.into());
        assert_eq!(referent.known().loans().count(), 0);
        assert_eq!(
            HoldingsFixture::values(&referent),
            [HeldValue::of(value)
                .moved(SlotMove::TO_THE_REFERENT)
                .expect("a value may hold a reference")]
        );
    }

    #[test]
    fn each_reference_a_loan_is_held_within_keeps_it_one_layer_deeper() {
        let twice = Holdings::from(LoanId::Lent(1))
            .moved(&SlotMove::INTO_A_REFERENCE.into())
            .merged(Holdings::from(LoanId::Lent(2)))
            .moved(&SlotMove::INTO_A_REFERENCE.into());
        assert_eq!(HoldingsFixture::layer(&twice, 1), [LoanId::Lent(2)]);
        assert_eq!(HoldingsFixture::layer(&twice, 2), [LoanId::Lent(1)]);
        assert_eq!(
            HoldingsFixture::layer(
                &twice
                    .moved(&SlotMove::TO_THE_REFERENT.into())
                    .moved(&SlotMove::TO_THE_REFERENT.into()),
                0
            ),
            [LoanId::Lent(1)]
        );
    }

    #[test]
    fn narrowing_to_nothing_drops_capture_loans_and_marks_each_value() {
        let value = BindingId::from_index(2);
        let held = Holdings::from(CaptureLoans {
            result_captures: Holdings::default(),
            others: Holdings::from(LoanId::Lent(1)),
        })
        .merged(Holdings::from(LoanId::Lent(3)))
        .merged(Holdings::from(HeldValue::of(value)))
        .narrowed(KeptCaptures::Nothing);
        assert_eq!(HoldingsFixture::layer(&held, 0), [LoanId::Lent(3)]);
        assert_eq!(
            HoldingsFixture::values(&held),
            [HeldValue::of(value).narrowed(KeptCaptures::Nothing)]
        );
    }

    #[test]
    fn narrowing_to_a_result_drops_the_capture_loans_no_returned_closure_keeps() {
        let value = BindingId::from_index(2);
        let held = Holdings::from(CaptureLoans {
            result_captures: Holdings::from(LoanId::Lent(1)),
            others: Holdings::from(LoanId::Lent(2)),
        })
        .merged(Holdings::from(LoanId::Lent(3)))
        .merged(Holdings::from(HeldValue::of(value)))
        .narrowed(KeptCaptures::ResultCaptures);
        assert_eq!(
            HoldingsFixture::layer(&held, 0),
            [LoanId::Lent(1), LoanId::Lent(3)]
        );
        assert_eq!(
            HoldingsFixture::layer(&held.clone().narrowed(KeptCaptures::Nothing), 0),
            [LoanId::Lent(3)]
        );
        assert_eq!(
            HoldingsFixture::values(&held),
            [HeldValue::of(value).narrowed(KeptCaptures::ResultCaptures)]
        );
    }
}
