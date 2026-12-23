use std::iter;

use super::capture_sets::CaptureSets;
use super::certainty::Certainty;
use super::held_value::HeldValue;
use super::kept_captures::KeptCaptures;
use super::layer_placement::LayerPlacement;
use super::loan_id::LoanId;
use super::loan_layer::LoanLayer;
use super::loan_layers::LoanLayers;
use super::sorted_set::SortedSet;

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

pub struct OutermostLayer<'h>(pub &'h Holdings);

pub struct LazyItems {
    pub source: Holdings,
    pub items: Holdings,
}

pub struct LentByPlaces {
    pub held: Holdings,
}

pub struct HeldParts {
    pub loans: LoanLayers,
    pub captures: CaptureSets,
    pub values: SortedSet<HeldValue>,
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
        } = self;
        Self {
            loans: Self::loans_kept(loans, &captures, kept),
            captures: captures.narrowed(kept),
            values: values
                .iter()
                .map(|value| value.keeping(value.kept().narrowed(kept)))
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

    fn with_values_of_places(self) -> Self {
        Self {
            values: self
                .values
                .iter()
                .map(|value| value.keeping(value.kept().of_places()))
                .collect(),
            ..self
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        self.loans.extend(other.loans.loans());
        self.captures.extend(&other.captures);
        self.values.extend(other.values.iter());
        self
    }

    fn is_empty(&self) -> bool {
        self.loans.is_empty() && self.captures.is_empty() && self.values.is_empty()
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

    pub fn loans(&self) -> impl Iterator<Item = (LoanLayer, LoanId)> + '_ {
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
            .filter_map(|value| {
                let steps = value.steps();
                Some(value.stepping(steps.then_placed(moved(steps.placement())?)))
            })
            .collect()
    }
}

impl From<HeldParts> for Holdings {
    fn from(parts: HeldParts) -> Self {
        Self {
            loans: parts.loans,
            captures: parts.captures,
            values: parts.values,
        }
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

impl From<OutermostLayer<'_>> for Holdings {
    fn from(OutermostLayer(held): OutermostLayer<'_>) -> Self {
        Self {
            loans: held.loans.outermost(),
            captures: held.captures.clone(),
            values: held.moved_values(LayerPlacement::outermost),
        }
    }
}

impl From<LentByPlaces> for Holdings {
    fn from(lent: LentByPlaces) -> Self {
        let held = lent.held.with_values_of_places();
        let loans = held
            .loans()
            .filter(|(_, loan)| !loan.lends_a_temporary())
            .collect();
        Self { loans, ..held }
    }
}

impl From<LazyItems> for Holdings {
    fn from(lazy: LazyItems) -> Self {
        let kept_by_items: SortedSet<LoanId> = lazy
            .items
            .loans()
            .filter(|(layer, loan)| {
                Certainty::from(*layer) == Certainty::Certain || !loan.lends_a_temporary()
            })
            .map(|(_, loan)| loan)
            .collect();
        let kept_until_read: SortedSet<LoanId> = lazy
            .source
            .loans()
            .map(|(_, loan)| loan)
            .filter(|loan| !kept_by_items.contains(loan))
            .collect();
        let mut held = lazy.source.with_values_of_places().merged(lazy.items);
        held.captures
            .extend(&CaptureSets::new(kept_until_read.clone(), kept_until_read));
        held
    }
}

impl From<LoanId> for Holdings {
    fn from(loan: LoanId) -> Self {
        Self {
            loans: iter::once((LoanLayer::TOP, loan)).collect(),
            captures: CaptureSets::default(),
            values: SortedSet::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptureLoans, Holdings, LazyItems};
    use crate::core::BindingId;
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::kept_loans::KeptLoans;
    use crate::ownership::loans::layer_placement::LayerPlacement;
    use crate::ownership::loans::layer_steps::LayerSteps;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;

    struct HoldingsFixture;

    impl HoldingsFixture {
        fn layer(holdings: &Holdings, depth: usize) -> Vec<LoanId> {
            holdings
                .loans()
                .filter(|(at, _)| *at == LoanLayer::from(LoanDepth::at(depth)))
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
                .map(|placement| HeldValue::of(value)
                    .stepping(LayerSteps::NONE.then_placed(placement)))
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
            [HeldValue::of(value).keeping(KeptLoans::ALL.narrowed(KeptCaptures::Nothing))]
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
            [HeldValue::of(value).keeping(KeptLoans::ALL.narrowed(KeptCaptures::ResultCaptures))]
        );
    }

    #[test]
    fn a_read_item_drops_the_loan_of_a_temporary_that_it_only_possibly_holds() {
        let place = LoanId::new(1);
        let temporary = LoanId::of_temporary(2);
        let source = Holdings::from(place).merged(Holdings::from(temporary));
        let layered = |loan, layer: LoanLayer| Holdings {
            loans: [(layer, loan)].into_iter().collect(),
            ..Holdings::default()
        };
        let possible = LoanLayer::TOP & Certainty::Possible;
        let read = |temporary_layer| {
            let items = layered(place, possible).merged(layered(temporary, temporary_layer));
            let iterator = Holdings::from(LazyItems {
                source: source.clone(),
                items,
            });
            let held: Vec<LoanId> = iterator
                .narrowed(KeptCaptures::Nothing)
                .loans()
                .map(|(_, loan)| loan)
                .collect();
            (held.contains(&place), held.contains(&temporary))
        };
        assert_eq!(read(possible), (true, false));
        assert_eq!(read(LoanLayer::TOP), (true, true));
    }
}
