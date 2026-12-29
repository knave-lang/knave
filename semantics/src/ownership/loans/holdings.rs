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
            ..self
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        if other.holds_nothing() {
            return self;
        }
        if self.holds_nothing() {
            return other;
        }
        self.known.extend(&other.known);
        self.lost.extend(&other.lost);
        self
    }

    fn holds_nothing(&self) -> bool {
        self.is_empty() && self.known.captures().is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.loans().next().is_none()
            && self.known.values().next().is_none()
            && self.lost.is_empty()
    }

    pub fn moved(self, links: &SlotLinks) -> Self {
        if self.is_empty() || *links == SlotMove::STAY.into() {
            return self;
        }
        Self {
            known: self.known.moved(links),
            lost: self.lost.moved(links),
        }
    }

    pub fn loans(&self) -> impl Iterator<Item = (Slot, LoanId)> + '_ {
        self.known.loans()
    }

    pub fn known(&self) -> &KnownHoldings {
        &self.known
    }

    pub fn lost(&self) -> &LostSlots {
        &self.lost
    }
}

impl From<HeldValue> for Holdings {
    fn from(value: HeldValue) -> Self {
        Self {
            known: value.into(),
            ..Self::default()
        }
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
            .loans()
            .map(|(_, loan)| loan)
            .collect();
        let held = loans.result_captures.merged(loans.others);
        let all = held.loans().map(|(_, loan)| loan).collect();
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
        Self {
            known: slotted.into(),
            ..Self::default()
        }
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
        assert_eq!(referent.loans().count(), 0);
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
