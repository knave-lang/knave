use std::iter;

use super::capture_sets::CaptureSets;
use super::held_loan::HeldLoan;
use super::held_value::HeldValue;
use super::kept_captures::KeptCaptures;
use super::layer_placement::LayerPlacement;
use super::loan_id::LoanId;
use super::loan_layers::LoanLayers;
use super::part_moves::PartMoves;
use super::sorted_set::SortedSet;
use super::value_placement::ValuePlacement;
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

pub struct MovedParts<'m> {
    pub held: &'m Holdings,
    pub loans: &'m dyn Fn(LoanId) -> PartMoves,
    pub values: &'m dyn Fn(HeldValue) -> PartMoves,
}

pub struct HeldByName<'h> {
    pub name: BindingId,
    pub named: &'h Holdings,
    pub held: Holdings,
}

pub struct OutermostLayer<'h>(pub &'h Holdings);

impl Holdings {
    pub const NOTHING: &'static Self = &Self {
        loans: LoanLayers::EMPTY,
        captures: CaptureSets::EMPTY,
        values: SortedSet::EMPTY,
    };

    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        let Self {
            loans,
            captures,
            values,
        } = self;
        Self {
            loans: Self::loans_kept(loans, &captures, kept),
            captures: captures.narrowed(kept),
            values: (values.iter())
                .filter(|value| {
                    kept.include_what_computes() || !value.placement().part.only_computes()
                })
                .map(|value| value.narrowed(kept))
                .collect(),
        }
    }

    fn loans_kept(loans: LoanLayers, captures: &CaptureSets, kept: KeptCaptures) -> LoanLayers {
        if captures.is_empty() && kept.include_what_computes() {
            return loans;
        }
        (loans.loans())
            .filter(|held| kept.include_what_computes() || !held.only_computes())
            .filter(|held| captures.keeps(kept, held.loan))
            .collect()
    }

    pub fn merged(mut self, other: Self) -> Self {
        if self == Self::default() {
            return other;
        }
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

    pub fn moved(self, moves: &PartMoves) -> Self {
        if moves.change_nothing() {
            return self;
        }
        Self {
            loans: self.loans.moved(moves),
            values: (self.values.iter())
                .flat_map(|value| Self::moved_value(value, moves))
                .collect(),
            captures: self.captures,
        }
    }

    pub fn loans(&self) -> impl Iterator<Item = HeldLoan> + '_ {
        self.loans.loans()
    }

    pub fn values(&self) -> impl Iterator<Item = HeldValue> + '_ {
        self.values.iter()
    }

    fn moved_value<'m>(
        value: HeldValue,
        moves: &'m PartMoves,
    ) -> impl Iterator<Item = HeldValue> + 'm {
        (value.placement().moved(moves)).map(move |placement| value.moved_to(placement))
    }

    fn moved_values(
        &self,
        moved: impl Fn(LayerPlacement) -> Option<LayerPlacement>,
    ) -> SortedSet<HeldValue> {
        self.values
            .iter()
            .filter_map(|value| {
                let placement = value.placement();
                let layers = moved(placement.layers)?;
                Some(value.moved_to(ValuePlacement {
                    layers,
                    ..placement
                }))
            })
            .collect()
    }
}

impl AsRef<CaptureSets> for Holdings {
    fn as_ref(&self) -> &CaptureSets {
        &self.captures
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
            .map(|held| held.loan)
            .collect();
        let held = loans.result_captures.merged(loans.others);
        let all = held.loans().map(|held| held.loan).collect();
        Self {
            captures: CaptureSets::new(all, result_captures),
            ..held
        }
    }
}

impl From<MovedParts<'_>> for Holdings {
    fn from(moved: MovedParts<'_>) -> Self {
        let held = moved.held;
        Self {
            loans: (held.loans())
                .flat_map(|loan| loan.moved(&(moved.loans)(loan.loan)).collect::<Vec<_>>())
                .collect(),
            values: (held.values())
                .flat_map(|value| {
                    Self::moved_value(value, &(moved.values)(value)).collect::<Vec<_>>()
                })
                .collect(),
            captures: held.captures.clone(),
        }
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
            loans: iter::once(HeldLoan::from(loan)).collect(),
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
    use crate::ownership::loans::value_placement::ValuePlacement;

    struct HoldingsFixture;

    impl HoldingsFixture {
        fn layer(holdings: &Holdings, depth: usize) -> Vec<LoanId> {
            holdings
                .loans()
                .filter(|held| held.depth == LoanDepth::at(depth))
                .map(|held| held.loan)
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
                .map(|layers| {
                    let placement = ValuePlacement {
                        layers,
                        ..ValuePlacement::UNMOVED
                    };
                    HeldValue::of(value).moved_to(placement)
                })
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
                .map(|layers| {
                    let placement = ValuePlacement {
                        layers,
                        ..ValuePlacement::UNMOVED
                    };
                    HeldValue::of(top).moved_to(placement)
                })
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
