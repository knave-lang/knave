use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::capture_sets::CaptureSets;
use super::held_value::{HeldRole, HeldValue};
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::slotted_loans::SlottedLoans;
use crate::core::BindingId;
use crate::ownership::loan_slots::Slot;

#[derive(Clone, Default)]
pub struct ValueRegions {
    loans: FxHashMap<BindingId, SlottedLoans>,
    sources: FxHashMap<BindingId, BTreeSet<HeldValue>>,
    captures: CaptureSets,
}

impl ValueRegions {
    pub fn flow_into(&mut self, binding: BindingId, held: &Holdings) {
        self.loans
            .entry(binding)
            .or_default()
            .extend(held.known().loans());
        self.sources
            .entry(binding)
            .or_default()
            .extend(held.known().values());
        self.captures.extend(held.known().captures());
    }

    pub fn resolved(mut self) -> Self {
        while self.grow() {}
        self
    }

    pub fn held(&self) -> impl Iterator<Item = (BindingId, LoanId)> + '_ {
        self.loans
            .iter()
            .flat_map(|(binding, held)| held.loans().map(move |(_, loan)| (*binding, loan)))
    }

    pub fn sources(&self, binding: BindingId) -> impl Iterator<Item = HeldValue> + '_ {
        self.sources.get(&binding).into_iter().flatten().copied()
    }

    pub fn flows(&self) -> impl Iterator<Item = (BindingId, HeldValue)> + '_ {
        (self.sources.iter())
            .flat_map(|(binding, sources)| sources.iter().map(|source| (*binding, *source)))
    }

    pub fn of_holdings(&self, held: &Holdings) -> BTreeSet<LoanId> {
        self.slotted(held).map(|(_, loan)| loan).collect()
    }

    pub fn slotted<'h>(&'h self, held: &'h Holdings) -> impl Iterator<Item = (Slot, LoanId)> + 'h {
        held.known()
            .loans()
            .chain(held.known().values().flat_map(|value| self.placed(value)))
    }

    fn slots_of(&self, binding: BindingId) -> impl Iterator<Item = (Slot, LoanId)> + '_ {
        self.loans
            .get(&binding)
            .into_iter()
            .flat_map(SlottedLoans::loans)
    }

    fn placed(&self, value: HeldValue) -> impl Iterator<Item = (Slot, LoanId)> + '_ {
        Some(value.binding())
            .filter(|_| value.role() == HeldRole::Value)
            .into_iter()
            .flat_map(|binding| self.slots_of(binding))
            .filter(move |(_, loan)| self.captures.keeps(value.kept_captures(), *loan))
            .filter_map(move |(slot, loan)| Some((value.placement().carry(slot)?, loan)))
    }

    fn grow(&mut self) -> bool {
        let regions: &Self = self;
        let additions: Vec<(BindingId, Slot, LoanId)> = regions
            .sources
            .iter()
            .flat_map(|(binding, sources)| {
                sources
                    .iter()
                    .flat_map(move |source| regions.missing_from(*binding, *source))
            })
            .collect();
        let grew = !additions.is_empty();
        for (binding, slot, loan) in additions {
            self.loans.entry(binding).or_default().insert(slot, loan);
        }
        grew
    }

    fn missing_from(
        &self,
        binding: BindingId,
        source: HeldValue,
    ) -> impl Iterator<Item = (BindingId, Slot, LoanId)> + '_ {
        self.placed(source)
            .filter(move |(slot, loan)| !self.holds(binding, *slot, *loan))
            .map(move |(slot, loan)| (binding, slot, loan))
    }

    fn holds(&self, binding: BindingId, slot: Slot, loan: LoanId) -> bool {
        self.loans
            .get(&binding)
            .is_some_and(|held| held.holds(slot, loan))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::ValueRegions;
    use crate::core::BindingId;
    use crate::ownership::loan_slots::{SlotMove, SlotPath};
    use crate::ownership::loans::held_value::{HeldRole, HeldValue};
    use crate::ownership::loans::holdings::{CaptureLoans, Holdings};
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;

    struct RegionFixture;

    impl RegionFixture {
        fn value(index: u32) -> BindingId {
            BindingId::from_index(index)
        }

        fn loans_of(regions: &ValueRegions, index: u32) -> Vec<LoanId> {
            let loans: BTreeSet<LoanId> = regions
                .held()
                .filter(|(value, _)| *value == Self::value(index))
                .map(|(_, loan)| loan)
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
        regions.flow_into(RegionFixture::value(1), &Holdings::from(LoanId::Lent(0)));
        let resolved = regions.resolved();
        assert_eq!(RegionFixture::loans_of(&resolved, 3), [LoanId::Lent(0)]);
    }

    #[test]
    fn the_loans_of_holdings_join_their_own_loans_and_their_values_regions() {
        let mut regions = ValueRegions::default();
        regions.flow_into(RegionFixture::value(1), &Holdings::from(LoanId::Lent(0)));
        let held = Holdings::from(HeldValue::of(RegionFixture::value(1)))
            .merged(Holdings::from(LoanId::Lent(4)));
        let loans: Vec<LoanId> = regions.resolved().of_holdings(&held).into_iter().collect();
        assert_eq!(loans, [LoanId::Lent(0), LoanId::Lent(4)]);
    }

    #[test]
    fn the_result_of_a_closure_holds_no_loan_of_the_closure_itself() {
        let mut regions = ValueRegions::default();
        let closure = RegionFixture::value(1);
        regions.flow_into(closure, &Holdings::from(LoanId::Lent(0)));
        let result = Holdings::from(HeldRole::CallResult.of(closure));
        assert!(regions.resolved().of_holdings(&result).is_empty());
    }

    #[test]
    fn a_value_that_holds_itself_deeper_settles_and_keeps_its_loan() {
        let mut regions = ValueRegions::default();
        let value = RegionFixture::value(1);
        regions.flow_into(value, &Holdings::from(LoanId::Lent(0)));
        regions.flow_into(
            value,
            &Holdings::from(HeldValue::of(value)).moved(&SlotMove::INTO_A_REFERENCE.into()),
        );
        assert_eq!(
            RegionFixture::loans_of(&regions.resolved(), 1),
            [LoanId::Lent(0)]
        );
    }

    #[test]
    fn the_longest_path_keeps_its_loans_under_any_referent() {
        let mut regions = ValueRegions::default();
        let buried = (0..=SlotPath::LONGEST).fold(Holdings::from(LoanId::Lent(0)), |held, _| {
            held.moved(&SlotMove::INTO_A_REFERENCE.into())
        });
        regions.flow_into(RegionFixture::value(1), &buried);
        let read = (0..=SlotPath::LONGEST).fold(
            Holdings::from(HeldValue::of(RegionFixture::value(1))),
            |held, _| held.moved(&SlotMove::TO_THE_REFERENT.into()),
        );
        let loans: Vec<LoanId> = regions.resolved().of_holdings(&read).into_iter().collect();
        assert_eq!(loans, [LoanId::Lent(0)]);
    }

    #[test]
    fn a_value_kept_by_a_result_keeps_only_the_capture_loans_its_result_keeps() {
        let mut regions = ValueRegions::default();
        let maker = RegionFixture::value(1);
        regions.flow_into(
            maker,
            &Holdings::from(CaptureLoans {
                result_captures: Holdings::from(LoanId::Lent(0)),
                others: Holdings::from(LoanId::Lent(1)),
            })
            .merged(Holdings::from(LoanId::Lent(2))),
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
            [LoanId::Lent(0), LoanId::Lent(1), LoanId::Lent(2)]
        );
        assert_eq!(
            loans_through(kept.narrowed(KeptCaptures::ResultCaptures)),
            [LoanId::Lent(0), LoanId::Lent(2)]
        );
        assert_eq!(
            loans_through(kept.narrowed(KeptCaptures::Nothing)),
            [LoanId::Lent(2)]
        );
    }
}
