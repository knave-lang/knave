use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::capture_sets::CaptureSets;
use super::held_value::{HeldRole, HeldValue};
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::loan_id::LoanId;
use super::loan_layer::LoanLayer;
use super::loan_layers::LoanLayers;
use super::loan_shapes::LoanShapes;
use crate::core::BindingId;

pub struct ValueRegions<'w> {
    loans: FxHashMap<BindingId, LoanLayers>,
    sources: FxHashMap<BindingId, BTreeSet<HeldValue>>,
    captures: CaptureSets,
    changes: LayerChanges<'w>,
}

impl<'w> ValueRegions<'w> {
    pub fn new(shapes: &'w LoanShapes<'w>) -> Self {
        Self {
            loans: FxHashMap::default(),
            sources: FxHashMap::default(),
            captures: CaptureSets::default(),
            changes: LayerChanges::new(shapes),
        }
    }

    pub fn changes(&mut self) -> &mut LayerChanges<'w> {
        &mut self.changes
    }

    pub fn flow_into(&mut self, binding: BindingId, held: &Holdings) {
        self.hold(binding, held);
        self.sources
            .entry(binding)
            .or_default()
            .extend(held.values());
        self.captures.extend(held.captures());
    }

    pub fn hold(&mut self, binding: BindingId, held: &Holdings) {
        self.loans.entry(binding).or_default().extend(held.loans());
    }

    pub fn defines(&self, binding: BindingId) -> bool {
        self.sources.contains_key(&binding)
    }

    pub fn captured(&self, returned: &Holdings) -> BTreeSet<BindingId> {
        self.sources
            .values()
            .flatten()
            .copied()
            .chain(returned.values())
            .map(|value| value.binding())
            .filter(|binding| !self.defines(*binding))
            .collect()
    }

    pub fn resolved(mut self) -> Self {
        while self.grow() {}
        self
    }

    pub fn held(&self) -> impl Iterator<Item = (BindingId, LoanId)> + '_ {
        self.loans
            .iter()
            .flat_map(|(binding, layers)| layers.loans().map(move |(_, loan)| (*binding, loan)))
    }

    pub fn sources(&self, binding: BindingId) -> impl Iterator<Item = HeldValue> + '_ {
        self.sources.get(&binding).into_iter().flatten().copied()
    }

    pub fn layers_of_holdings<'h>(
        &'h self,
        held: &'h Holdings,
    ) -> impl Iterator<Item = (LoanLayer, LoanId)> + 'h {
        held.loans()
            .chain(held.values().flat_map(|value| self.placed(value)))
    }

    fn layers_of(&self, binding: BindingId) -> impl Iterator<Item = (LoanLayer, LoanId)> + '_ {
        self.loans
            .get(&binding)
            .into_iter()
            .flat_map(LoanLayers::loans)
    }

    fn placed(&self, value: HeldValue) -> impl Iterator<Item = (LoanLayer, LoanId)> + '_ {
        self.layers_of(value.binding())
            .filter_map(move |(layer, loan)| {
                let is_kept =
                    value.role() == HeldRole::Value && value.kept().include(loan, &self.captures);
                is_kept.then(|| (self.changes.layers(value.steps(), layer), loan))
            })
            .flat_map(|(layers, loan)| layers.into_iter().map(move |layer| (layer, loan)))
    }

    fn grow(&mut self) -> bool {
        let regions: &Self = self;
        let additions: Vec<(BindingId, LoanLayer, LoanId)> = regions
            .sources
            .iter()
            .flat_map(|(binding, sources)| {
                sources
                    .iter()
                    .flat_map(move |source| regions.missing_from(*binding, *source))
            })
            .collect();
        let grew = !additions.is_empty();
        for (binding, layer, loan) in additions {
            self.loans.entry(binding).or_default().insert(layer, loan);
        }
        grew
    }

    fn missing_from(
        &self,
        binding: BindingId,
        source: HeldValue,
    ) -> impl Iterator<Item = (BindingId, LoanLayer, LoanId)> + '_ {
        self.placed(source)
            .filter(move |(layer, loan)| !self.holds(binding, *layer, *loan))
            .map(move |(layer, loan)| (binding, layer, loan))
    }

    fn holds(&self, binding: BindingId, layer: LoanLayer, loan: LoanId) -> bool {
        self.loans
            .get(&binding)
            .is_some_and(|layers| layers.holds(layer, loan))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::ValueRegions;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::{CaptureLoans, Holdings};
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::kept_loans::KeptLoans;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::types::{TypedProgram, TypedSource};

    struct RegionFixture;

    impl RegionFixture {
        fn loans_in(regions: &ValueRegions<'_>, held: &Holdings) -> Vec<LoanId> {
            let loans: BTreeSet<LoanId> = regions
                .layers_of_holdings(held)
                .map(|(_, loan)| loan)
                .collect();
            loans.into_iter().collect()
        }

        fn program() -> TypedProgram {
            TypedSource::expand("(defn main () (println 1))").typed()
        }

        fn value(index: u32) -> BindingId {
            BindingId::from_index(index)
        }

        fn loans_of(regions: &ValueRegions<'_>, index: u32) -> Vec<LoanId> {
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
        let program = RegionFixture::program();
        let shapes = LoanShapes::new(&program);
        let mut regions = ValueRegions::new(&shapes);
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
        let program = RegionFixture::program();
        let shapes = LoanShapes::new(&program);
        let mut regions = ValueRegions::new(&shapes);
        regions.flow_into(RegionFixture::value(1), &Holdings::from(LoanId::new(0)));
        let held = Holdings::from(HeldValue::of(RegionFixture::value(1)))
            .merged(Holdings::from(LoanId::new(4)));
        let loans = RegionFixture::loans_in(&regions.resolved(), &held);
        assert_eq!(loans, [LoanId::new(0), LoanId::new(4)]);
    }

    #[test]
    fn a_value_that_holds_itself_deeper_settles_and_keeps_its_loan() {
        let program = RegionFixture::program();
        let shapes = LoanShapes::new(&program);
        let mut regions = ValueRegions::new(&shapes);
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
        let program = RegionFixture::program();
        let shapes = LoanShapes::new(&program);
        let mut regions = ValueRegions::new(&shapes);
        let buried = (0..=LoanDepth::DEEPEST.index())
            .fold(Holdings::from(LoanId::new(0)), |held, _| held.within());
        regions.flow_into(RegionFixture::value(1), &buried);
        let read = (0..=LoanDepth::DEEPEST.index()).fold(
            Holdings::from(HeldValue::of(RegionFixture::value(1))),
            |held, _| held.referent(),
        );
        let loans = RegionFixture::loans_in(&regions.resolved(), &read);
        assert_eq!(loans, [LoanId::new(0)]);
    }

    #[test]
    fn a_value_kept_by_a_result_keeps_only_the_capture_loans_its_result_keeps() {
        let program = RegionFixture::program();
        let shapes = LoanShapes::new(&program);
        let mut regions = ValueRegions::new(&shapes);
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
            RegionFixture::loans_in(&resolved, &Holdings::from(held))
        };
        let kept = HeldValue::of(maker);
        assert_eq!(
            loans_through(kept),
            [LoanId::new(0), LoanId::new(1), LoanId::new(2)]
        );
        assert_eq!(
            loans_through(kept.keeping(KeptLoans::ALL.narrowed(KeptCaptures::ResultCaptures))),
            [LoanId::new(0), LoanId::new(2)]
        );
        assert_eq!(
            loans_through(kept.keeping(KeptLoans::ALL.narrowed(KeptCaptures::Nothing))),
            [LoanId::new(2)]
        );
    }
}
