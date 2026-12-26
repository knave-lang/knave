use std::iter;

use super::capture_sets::CaptureSets;
use super::certainty::Certainty;
use super::held_through::HeldThrough;
use super::held_until::HeldUntil;
use super::held_value::HeldValue;
use super::item_owner::ItemOwner;
use super::item_source::ItemSource;
use super::kept_captures::KeptCaptures;
use super::kept_loans::KeptLoans;
use super::layer_marks::LayerMarks;
use super::layer_placement::LayerPlacement;
use super::loan_id::LoanId;
use super::loan_layer::LoanLayer;
use super::loan_layers::LoanLayers;
use super::outer_reference::OuterReference;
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

pub struct LostItem {
    pub held: Holdings,
}

pub struct CoercibleView {
    pub held: Holdings,
}

pub struct CapturedByACallback(pub Holdings);

pub struct BehindACopiedReference(pub Holdings);

pub struct BorrowedFrom {
    pub owner: ItemOwner,
    pub held: Holdings,
}

pub struct HeldParts {
    pub loans: LoanLayers,
    pub captures: CaptureSets,
    pub values: SortedSet<HeldValue>,
}

impl Holdings {
    pub fn narrowed(self, kept: KeptCaptures) -> Self {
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
                .filter_map(|value| Some(value.keeping(value.kept().narrowed(kept)?)))
                .collect(),
        }
    }

    fn loans_kept(loans: LoanLayers, captures: &CaptureSets, kept: KeptCaptures) -> LoanLayers {
        let outlasts = |(layer, loan): &(LoanLayer, LoanId)| {
            LayerMarks::from(*layer).until.outlasts(kept) && captures.keeps(kept, *loan)
        };
        if loans.loans().all(|held| outlasts(&held)) {
            return loans;
        }
        loans.loans().filter(outlasts).collect()
    }

    fn marked(self, marks: impl Into<LayerMarks>) -> Self {
        let marks = marks.into();
        Self {
            loans: self
                .loans()
                .map(|(layer, loan)| (layer & marks, loan))
                .collect(),
            values: self
                .values()
                .map(|value| value.keeping(value.kept().marked(marks)))
                .collect(),
            captures: self.captures,
        }
    }

    fn of_a_lost_item(self) -> Self {
        let kept = KeptLoans::ALL.of_a_lost_item();
        Self {
            loans: self
                .loans()
                .map(|(layer, loan)| (kept.mark(layer, loan), loan))
                .collect(),
            values: self
                .values()
                .map(|value| value.keeping(value.kept().of_a_lost_item()))
                .collect(),
            captures: self.captures,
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

impl From<LostItem> for Holdings {
    fn from(lost: LostItem) -> Self {
        lost.held.of_a_lost_item()
    }
}

impl From<CoercibleView> for Holdings {
    fn from(view: CoercibleView) -> Self {
        view.held.marked(Certainty::Possible)
    }
}

impl From<LazyItems> for Holdings {
    fn from(lazy: LazyItems) -> Self {
        lazy.source.marked(HeldUntil::ItemsRead).merged(lazy.items)
    }
}

impl From<CapturedByACallback> for Holdings {
    fn from(CapturedByACallback(held): CapturedByACallback) -> Self {
        held.marked(LayerMarks::from(HeldThrough::CallbackCapture) & ItemSource::Capture.into())
    }
}

impl From<BehindACopiedReference> for Holdings {
    fn from(BehindACopiedReference(held): BehindACopiedReference) -> Self {
        held.marked(OuterReference::CopiedAway)
    }
}

impl From<BorrowedFrom> for Holdings {
    fn from(BorrowedFrom { owner, held }: BorrowedFrom) -> Self {
        held.marked(owner.when_borrowed())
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
    use std::collections::BTreeSet;

    use super::{CaptureLoans, Holdings, LazyItems};
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::kept_captures::KeptCaptures;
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

        fn narrowed(value: BindingId, kept: KeptCaptures) -> Vec<HeldValue> {
            Holdings::from(HeldValue::of(value))
                .narrowed(kept)
                .values()
                .collect()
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
            HoldingsFixture::narrowed(value, KeptCaptures::Nothing)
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
            HoldingsFixture::narrowed(value, KeptCaptures::ResultCaptures)
        );
    }

    #[test]
    fn a_read_result_holds_what_the_items_hold_and_nothing_else_of_the_source() {
        let read = LoanId::new(1);
        let left = LoanId::new(2);
        let source = BindingId::from_index(3);
        let iterator = Holdings::from(LazyItems {
            source: Holdings::from(read)
                .merged(Holdings::from(left))
                .merged(Holdings::from(HeldValue::of(source))),
            items: Holdings::from(read),
        });
        let held_by =
            |held: &Holdings| -> BTreeSet<LoanId> { held.loans().map(|(_, loan)| loan).collect() };
        assert_eq!(held_by(&iterator), BTreeSet::from([read, left]));
        assert_eq!(iterator.values().count(), 1);
        assert_eq!(
            iterator.narrowed(KeptCaptures::Nothing),
            Holdings::from(read)
        );
    }
}
