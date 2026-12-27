use std::iter;

use super::capture_sets::CaptureSets;
use super::held_value::HeldValue;
use super::kept_captures::KeptCaptures;
use super::loan_id::LoanId;
use super::lost_slots::LostSlots;
use super::slotted_loans::SlottedLoans;
use super::sorted_set::SortedSet;
use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Holdings {
    loans: SlottedLoans,
    captures: CaptureSets,
    values: SortedSet<HeldValue>,
    lost: LostSlots,
}

pub struct CaptureLoans {
    pub result_captures: Holdings,
    pub others: Holdings,
}

impl Holdings {
    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        if self.captures.is_empty() && self.values.is_empty() {
            return self;
        }
        let Self {
            loans,
            captures,
            values,
            lost,
        } = self;
        Self {
            loans: Self::loans_kept(loans, &captures, kept),
            captures: captures.narrowed(kept),
            values: values.iter().map(|value| value.narrowed(kept)).collect(),
            lost,
        }
    }

    fn loans_kept(loans: SlottedLoans, captures: &CaptureSets, kept: KeptCaptures) -> SlottedLoans {
        if captures.is_empty() {
            return loans;
        }
        loans
            .loans()
            .filter(|(_, loan)| captures.keeps(kept, *loan))
            .collect()
    }

    pub fn merged(mut self, other: Self) -> Self {
        if self.is_empty() && self.captures.is_empty() {
            return other;
        }
        self.loans.extend(other.loans.loans());
        self.captures.extend(&other.captures);
        self.values.extend(other.values.iter());
        self.lost.extend(&other.lost);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.loans.is_empty() && self.values.is_empty() && self.lost.is_empty()
    }

    pub fn moved(self, links: &SlotLinks) -> Self {
        if self.is_empty() || *links == SlotMove::STAY.into() {
            return self;
        }
        Self {
            loans: self.loans.moved(links),
            captures: self.captures,
            values: self
                .values
                .iter()
                .flat_map(|value| links.moves().filter_map(move |link| value.moved(link)))
                .collect(),
            lost: self.lost.moved(links),
        }
    }

    pub fn captures(&self) -> &CaptureSets {
        &self.captures
    }

    pub fn loans(&self) -> impl Iterator<Item = (Slot, LoanId)> + '_ {
        self.loans.loans()
    }

    pub fn values(&self) -> impl Iterator<Item = HeldValue> + '_ {
        self.values.iter()
    }
}

impl From<HeldValue> for Holdings {
    fn from(value: HeldValue) -> Self {
        Self {
            values: iter::once(value).collect(),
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

impl AsRef<LostSlots> for Holdings {
    fn as_ref(&self) -> &LostSlots {
        &self.lost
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
            captures: CaptureSets::new(all, result_captures),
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
            loans: iter::once(slotted).collect(),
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
            holdings.values().collect()
        }
    }

    #[test]
    fn a_loan_is_the_top_layer_and_a_value_keeps_its_own_layers() {
        let value = BindingId::from_index(2);
        let merged = Holdings::from(LoanId::new(1)).merged(Holdings::from(HeldValue::of(value)));
        assert_eq!(HoldingsFixture::layer(&merged, 0), [LoanId::new(1)]);
        assert_eq!(HoldingsFixture::values(&merged), [HeldValue::of(value)]);
    }

    #[test]
    fn the_referent_drops_the_top_layer() {
        let value = BindingId::from_index(2);
        let referent = Holdings::from(LoanId::new(1))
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
        let twice = Holdings::from(LoanId::new(1))
            .moved(&SlotMove::INTO_A_REFERENCE.into())
            .merged(Holdings::from(LoanId::new(2)))
            .moved(&SlotMove::INTO_A_REFERENCE.into());
        assert_eq!(HoldingsFixture::layer(&twice, 1), [LoanId::new(2)]);
        assert_eq!(HoldingsFixture::layer(&twice, 2), [LoanId::new(1)]);
        assert_eq!(
            HoldingsFixture::layer(
                &twice
                    .moved(&SlotMove::TO_THE_REFERENT.into())
                    .moved(&SlotMove::TO_THE_REFERENT.into()),
                0
            ),
            [LoanId::new(1)]
        );
    }

    #[test]
    fn narrowing_to_nothing_drops_capture_loans_and_marks_each_value() {
        let value = BindingId::from_index(2);
        let held = Holdings::from(CaptureLoans {
            result_captures: Holdings::default(),
            others: Holdings::from(LoanId::new(1)),
        })
        .merged(Holdings::from(LoanId::new(3)))
        .merged(Holdings::from(HeldValue::of(value)))
        .narrowed(KeptCaptures::Nothing);
        assert_eq!(HoldingsFixture::layer(&held, 0), [LoanId::new(3)]);
        assert_eq!(
            HoldingsFixture::values(&held),
            [HeldValue::of(value).narrowed(KeptCaptures::Nothing)]
        );
    }

    #[test]
    fn narrowing_to_a_result_drops_the_capture_loans_no_returned_closure_keeps() {
        let value = BindingId::from_index(2);
        let held = Holdings::from(CaptureLoans {
            result_captures: Holdings::from(LoanId::new(1)),
            others: Holdings::from(LoanId::new(2)),
        })
        .merged(Holdings::from(LoanId::new(3)))
        .merged(Holdings::from(HeldValue::of(value)))
        .narrowed(KeptCaptures::ResultCaptures);
        assert_eq!(
            HoldingsFixture::layer(&held, 0),
            [LoanId::new(1), LoanId::new(3)]
        );
        assert_eq!(
            HoldingsFixture::layer(&held.clone().narrowed(KeptCaptures::Nothing), 0),
            [LoanId::new(3)]
        );
        assert_eq!(
            HoldingsFixture::values(&held),
            [HeldValue::of(value).narrowed(KeptCaptures::ResultCaptures)]
        );
    }
}
