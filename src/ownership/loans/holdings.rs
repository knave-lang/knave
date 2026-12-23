use std::iter;

use rustc_hash::FxHashSet;

use super::capture_sets::CaptureSets;
use super::held_value::{HeldRole, HeldValue};
use super::kept_captures::KeptCaptures;
use super::layer_placement::LayerPlacement;
use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::loan_layers::LoanLayers;
use super::sorted_set::SortedSet;
use crate::core::BindingId;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Holdings {
    loans: LoanLayers,
    captures: CaptureSets,
    values: SortedSet<HeldValue>,
}

pub struct CaptureLoans {
    pub result_captures: Holdings,
    pub others: Holdings,
}

pub struct ComputingClosure<'c> {
    pub held: Holdings,
    pub computing_loans: Vec<LoanId>,
    pub item_values: &'c FxHashSet<BindingId>,
}

pub struct HeldByName<'h> {
    pub name: BindingId,
    pub named: &'h Holdings,
    pub held: Holdings,
}

pub struct OutermostLayer<'h>(pub &'h Holdings);

impl Holdings {
    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        if self.captures.is_empty() && self.values.is_empty() {
            return self;
        }
        let Self {
            loans,
            captures,
            values,
        } = self;
        Self {
            loans: Self::loans_kept(loans, &captures, kept),
            captures: captures.narrowed(kept),
            values: (values.iter())
                .filter(|value| value.role().is_kept(kept))
                .map(|value| value.narrowed(kept))
                .collect(),
        }
    }

    fn loans_kept(loans: LoanLayers, captures: &CaptureSets, kept: KeptCaptures) -> LoanLayers {
        if captures.is_empty() {
            return loans;
        }
        loans
            .loans()
            .filter(|(_, loan)| captures.keeps(kept, *loan))
            .collect()
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.loans.extend(other.loans.loans());
        self.captures.extend(&other.captures);
        self.values.extend(other.values.iter());
        self
    }

    pub fn referent(&self) -> Self {
        Self {
            loans: self.loans.referent(),
            captures: self.captures.clone(),
            values: self.moved_values(LayerPlacement::referent),
        }
    }

    pub fn within(self) -> Self {
        Self {
            loans: self.loans.within(),
            values: self.moved_values(|placement| Some(placement.within())),
            captures: self.captures,
        }
    }

    pub fn captures(&self) -> &CaptureSets {
        &self.captures
    }

    pub fn loans(&self) -> impl Iterator<Item = (LoanDepth, LoanId)> + '_ {
        self.loans.loans()
    }

    pub fn values(&self) -> impl Iterator<Item = HeldValue> + '_ {
        self.values.iter()
    }

    fn moved_values(
        &self,
        moved: impl Fn(LayerPlacement) -> Option<LayerPlacement>,
    ) -> SortedSet<HeldValue> {
        self.values
            .iter()
            .filter_map(|value| Some(value.moved_to(moved(value.placement())?)))
            .collect()
    }
}

impl From<HeldValue> for Holdings {
    fn from(value: HeldValue) -> Self {
        Self {
            loans: LoanLayers::default(),
            captures: CaptureSets::default(),
            values: iter::once(value).collect(),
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
            captures: CaptureSets::new(all, result_captures),
            ..held
        }
    }
}

impl From<ComputingClosure<'_>> for Holdings {
    fn from(closure: ComputingClosure<'_>) -> Self {
        let mut held = closure.held;
        held.captures.only_compute(closure.computing_loans);
        held.values = (held.values.iter())
            .map(|value| {
                if closure.item_values.contains(&value.binding()) {
                    value
                } else {
                    HeldRole::only_computing(value)
                }
            })
            .collect();
        held
    }
}

impl From<HeldByName<'_>> for Holdings {
    fn from(by_name: HeldByName<'_>) -> Self {
        let mut held = by_name.held;
        held.values = (held.values.iter())
            .filter(|value| value.binding() != by_name.name)
            .collect();
        held.merged(by_name.named.clone())
    }
}

impl From<OutermostLayer<'_>> for Holdings {
    fn from(OutermostLayer(held): OutermostLayer<'_>) -> Self {
        Self {
            loans: held.loans.outermost(),
            captures: held.captures.clone(),
            values: held.moved_values(LayerPlacement::outermost),
        }
    }
}

impl From<LoanId> for Holdings {
    fn from(loan: LoanId) -> Self {
        Self {
            loans: iter::once((LoanDepth::TOP, loan)).collect(),
            captures: CaptureSets::default(),
            values: SortedSet::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptureLoans, HeldByName, Holdings, OutermostLayer};
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::layer_placement::LayerPlacement;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;

    struct HoldingsFixture;

    impl HoldingsFixture {
        fn layer(holdings: &Holdings, depth: usize) -> Vec<LoanId> {
            holdings
                .loans()
                .filter(|(at, _)| *at == LoanDepth::at(depth))
                .map(|(_, loan)| loan)
                .collect()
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
            .referent();
        assert_eq!(referent.loans().count(), 0);
        assert_eq!(
            HoldingsFixture::values(&referent),
            LayerPlacement::UNMOVED
                .referent()
                .map(|placement| HeldValue::of(value).moved_to(placement))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_outermost_keeps_only_what_the_top_layer_holds() {
        let top = BindingId::from_index(2);
        let beneath = BindingId::from_index(3);
        let held = Holdings::from(LoanId::new(1))
            .merged(Holdings::from(HeldValue::of(beneath)))
            .within()
            .merged(Holdings::from(LoanId::new(2)))
            .merged(Holdings::from(HeldValue::of(top)));
        let outermost = Holdings::from(OutermostLayer(&held));
        assert_eq!(HoldingsFixture::layer(&outermost, 0), [LoanId::new(2)]);
        assert_eq!(outermost.loans().count(), 1);
        assert_eq!(
            HoldingsFixture::values(&outermost),
            LayerPlacement::UNMOVED
                .outermost()
                .map(|placement| HeldValue::of(top).moved_to(placement))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn each_reference_a_loan_is_held_within_keeps_it_one_layer_deeper() {
        let twice = Holdings::from(LoanId::new(1))
            .within()
            .merged(Holdings::from(LoanId::new(2)))
            .within();
        assert_eq!(HoldingsFixture::layer(&twice, 1), [LoanId::new(2)]);
        assert_eq!(HoldingsFixture::layer(&twice, 2), [LoanId::new(1)]);
        assert_eq!(
            HoldingsFixture::layer(&twice.referent().referent(), 0),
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

    #[test]
    fn a_named_closure_passes_what_it_holds_in_place_of_its_name() {
        let (name, captured, beside) = (
            BindingId::from_index(1),
            BindingId::from_index(2),
            BindingId::from_index(3),
        );
        let passed = Holdings::from(HeldByName {
            name,
            named: &Holdings::from(HeldValue::of(captured)),
            held: Holdings::from(HeldValue::of(name)).merged(Holdings::from(HeldValue::of(beside))),
        });
        assert_eq!(
            HoldingsFixture::values(&passed),
            [HeldValue::of(captured), HeldValue::of(beside)]
        );
    }
}
