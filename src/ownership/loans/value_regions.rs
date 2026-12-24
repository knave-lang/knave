use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::capture_sets::CaptureSets;
use super::held_loan::HeldLoan;
use super::held_value::{HeldRole, HeldValue};
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_layers::LoanLayers;
use super::part_placement::PartPlacement;
use super::value_placement::ValuePlacement;
use crate::core::BindingId;

#[derive(Default)]
pub struct ValueRegions {
    loans: FxHashMap<BindingId, LoanLayers>,
    sources: FxHashMap<BindingId, BTreeSet<HeldValue>>,
    captures: CaptureSets,
}

impl ValueRegions {
    pub fn flow_into(&mut self, binding: BindingId, held: &Holdings) {
        self.loans.entry(binding).or_default().extend(held.loans());
        self.sources
            .entry(binding)
            .or_default()
            .extend(held.values());
        self.captures.extend(held.as_ref());
    }

    pub fn resolved(mut self) -> Self {
        while self.grow() {}
        self
    }

    pub fn held(&self) -> impl Iterator<Item = (BindingId, HeldLoan)> + '_ {
        self.loans
            .iter()
            .flat_map(|(binding, layers)| layers.loans().map(move |held| (*binding, held)))
    }

    pub fn sources(&self, binding: BindingId) -> impl Iterator<Item = HeldValue> + '_ {
        self.sources.get(&binding).into_iter().flatten().copied()
    }

    pub fn of_holdings(&self, held: &Holdings) -> BTreeSet<LoanId> {
        self.layered(held).map(|held| held.loan).collect()
    }

    pub fn reached_from(&self, held: &Holdings) -> BTreeSet<(BindingId, PartPlacement)> {
        let mut reached = BTreeSet::new();
        let mut pending: Vec<HeldValue> = held.values().collect();
        while let Some(value) = pending.pop() {
            if reached.insert((value.binding(), value.placement().part)) {
                pending.extend(self.sources(value.binding()).filter_map(|source| {
                    let part = value.placement().part.after(source.placement().part)?;
                    let kept = value.kept_captures();
                    (kept.include_what_computes() || !part.only_computes()).then(|| {
                        source.narrowed(kept).moved_to(ValuePlacement {
                            part,
                            ..source.placement()
                        })
                    })
                }));
            }
        }
        reached
    }

    pub fn layered<'h>(&'h self, held: &'h Holdings) -> impl Iterator<Item = HeldLoan> + 'h {
        held.loans()
            .chain(held.values().flat_map(|value| self.placed(value)))
    }

    fn layers_of(&self, binding: BindingId) -> impl Iterator<Item = HeldLoan> + '_ {
        self.loans
            .get(&binding)
            .into_iter()
            .flat_map(LoanLayers::loans)
    }

    fn placed(&self, value: HeldValue) -> impl Iterator<Item = HeldLoan> + '_ {
        let kept = value.kept_captures();
        Some(value.binding())
            .filter(|_| value.role() != HeldRole::CallResult)
            .into_iter()
            .flat_map(|binding| self.layers_of(binding))
            .filter(move |held| self.captures.keeps(kept, held.loan))
            .filter_map(move |held| {
                Some(HeldLoan {
                    depth: value.placement().layers.placed(held.depth)?,
                    part: value.placement().part.placed(held.part)?,
                    ..held
                })
            })
            .filter(move |held| kept.include_what_computes() || !held.only_computes())
    }

    fn grow(&mut self) -> bool {
        let regions: &Self = self;
        let additions: Vec<(BindingId, HeldLoan)> = regions
            .sources
            .iter()
            .flat_map(|(binding, sources)| {
                sources
                    .iter()
                    .flat_map(move |source| regions.missing_from(*binding, *source))
            })
            .collect();
        let grew = !additions.is_empty();
        for (binding, held) in additions {
            self.loans.entry(binding).or_default().insert(held);
        }
        grew
    }

    fn missing_from(
        &self,
        binding: BindingId,
        source: HeldValue,
    ) -> impl Iterator<Item = (BindingId, HeldLoan)> + '_ {
        self.placed(source)
            .filter(move |held| !self.holds(binding, *held))
            .map(move |held| (binding, held))
    }

    fn holds(&self, binding: BindingId, held: HeldLoan) -> bool {
        self.loans
            .get(&binding)
            .is_some_and(|layers| layers.holds(held))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::ValueRegions;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::{HeldRole, HeldValue};
    use crate::ownership::loans::holdings::{CaptureLoans, Holdings};
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::part_moves::PartMoves;
    use crate::ownership::loans::part_placement::PartPlacement;

    struct RegionFixture;

    impl RegionFixture {
        fn value(index: u32) -> BindingId {
            BindingId::from_index(index)
        }

        fn loans_of(regions: &ValueRegions, index: u32) -> Vec<LoanId> {
            let loans: BTreeSet<LoanId> = regions
                .held()
                .filter(|(value, _)| *value == Self::value(index))
                .map(|(_, held)| held.loan)
                .collect();
            loans.into_iter().collect()
        }
    }

    #[test]
    fn a_value_holds_the_loans_of_every_value_that_flows_into_it() {
        let mut regions = ValueRegions::default();
        regions.flow_into(
            RegionFixture::value(3),
            &Holdings::from(HeldValue::of(RegionFixture::value(2))),
        );
        regions.flow_into(
            RegionFixture::value(2),
            &Holdings::from(HeldValue::of(RegionFixture::value(1))),
        );
        regions.flow_into(RegionFixture::value(1), &Holdings::from(LoanId::new(0)));
        let resolved = regions.resolved();
        assert_eq!(RegionFixture::loans_of(&resolved, 3), [LoanId::new(0)]);
    }

    #[test]
    fn the_loans_of_holdings_join_their_own_loans_and_their_values_regions() {
        let mut regions = ValueRegions::default();
        regions.flow_into(RegionFixture::value(1), &Holdings::from(LoanId::new(0)));
        let held = Holdings::from(HeldValue::of(RegionFixture::value(1)))
            .merged(Holdings::from(LoanId::new(4)));
        let loans: Vec<LoanId> = regions.resolved().of_holdings(&held).into_iter().collect();
        assert_eq!(loans, [LoanId::new(0), LoanId::new(4)]);
    }

    #[test]
    fn the_result_of_a_closure_holds_no_loan_of_the_closure_itself() {
        let mut regions = ValueRegions::default();
        let closure = RegionFixture::value(1);
        regions.flow_into(closure, &Holdings::from(LoanId::new(0)));
        let result = Holdings::from(HeldRole::CallResult.of(closure));
        assert!(regions.resolved().of_holdings(&result).is_empty());
    }

    #[test]
    fn a_value_that_holds_itself_deeper_settles_and_keeps_its_loan() {
        let mut regions = ValueRegions::default();
        let value = RegionFixture::value(1);
        regions.flow_into(value, &Holdings::from(LoanId::new(0)));
        regions.flow_into(value, &Holdings::from(HeldValue::of(value)).within());
        assert_eq!(
            RegionFixture::loans_of(&regions.resolved(), 1),
            [LoanId::new(0)]
        );
    }

    #[test]
    fn the_deepest_layer_keeps_its_loans_under_any_referent() {
        let mut regions = ValueRegions::default();
        let buried = (0..=LoanDepth::DEEPEST.index())
            .fold(Holdings::from(LoanId::new(0)), |held, _| held.within());
        regions.flow_into(RegionFixture::value(1), &buried);
        let read = (0..=LoanDepth::DEEPEST.index()).fold(
            Holdings::from(HeldValue::of(RegionFixture::value(1))),
            |held, _| held.referent(),
        );
        let loans: Vec<LoanId> = regions.resolved().of_holdings(&read).into_iter().collect();
        assert_eq!(loans, [LoanId::new(0)]);
    }

    #[test]
    fn a_value_kept_by_a_result_keeps_only_the_capture_loans_its_result_keeps() {
        let mut regions = ValueRegions::default();
        let maker = RegionFixture::value(1);
        regions.flow_into(
            maker,
            &Holdings::from(CaptureLoans {
                result_captures: Holdings::from(LoanId::new(0)),
                others: Holdings::from(LoanId::new(1)),
            })
            .merged(Holdings::from(LoanId::new(2))),
        );
        let resolved = regions.resolved();
        let loans_through = |held: HeldValue| -> Vec<LoanId> {
            resolved
                .of_holdings(&Holdings::from(held))
                .into_iter()
                .collect()
        };
        let kept = HeldValue::of(maker);
        assert_eq!(
            loans_through(kept),
            [LoanId::new(0), LoanId::new(1), LoanId::new(2)]
        );
        assert_eq!(
            loans_through(kept.narrowed(KeptCaptures::ResultCaptures)),
            [LoanId::new(0), LoanId::new(2)]
        );
        assert_eq!(
            loans_through(kept.narrowed(KeptCaptures::Nothing)),
            [LoanId::new(2)]
        );
    }

    #[test]
    fn a_loan_that_arrives_through_a_computing_value_is_no_part_of_an_item() {
        let mut regions = ValueRegions::default();
        let (captured, iterator) = (RegionFixture::value(1), RegionFixture::value(2));
        regions.flow_into(captured, &Holdings::from(LoanId::new(0)));
        let computing = PartMoves::from(vec![PartPlacement::COMPUTING]);
        let captured = Holdings::from(HeldValue::of(captured)).moved(&computing);
        regions.flow_into(iterator, &captured);
        let resolved = regions.resolved();
        let held = Holdings::from(HeldValue::of(iterator));
        assert_eq!(resolved.of_holdings(&held).len(), 1);
        let item = held.narrowed(KeptCaptures::Items);
        assert!(resolved.of_holdings(&item).is_empty());
    }
}
