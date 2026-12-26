use rustc_hash::FxHashMap;

use super::held_value::{HeldRole, HeldValue};
use super::holdings::Holdings;
use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::loan_layers::LoanLayers;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct RegionReach<'r> {
    regions: &'r ValueRegions,
    reached: FxHashMap<BindingId, LoanLayers>,
}

impl<'r> RegionReach<'r> {
    pub fn new(regions: &'r ValueRegions) -> Self {
        Self {
            regions,
            reached: FxHashMap::default(),
        }
    }

    pub fn loans_of(mut self, held: &Holdings) -> Vec<LoanId> {
        let mut loans: Vec<LoanId> = held.loans().map(|(_, loan)| loan).collect();
        for value in held.values() {
            loans.extend(self.of_value(value).into_iter().map(|(_, loan)| loan));
        }
        loans
    }

    fn of_value(&mut self, value: HeldValue) -> Vec<(LoanDepth, LoanId)> {
        if value.role() == HeldRole::CallResult {
            return Vec::new();
        }
        let layers = self.of_binding(value.binding());
        self.regions.kept_from(value, layers.loans()).collect()
    }

    fn of_binding(&mut self, binding: BindingId) -> LoanLayers {
        if let Some(reached) = self.reached.get(&binding) {
            return reached.clone();
        }
        let mut layers: LoanLayers = self
            .regions
            .layered(&Holdings::from(HeldValue::of(binding)))
            .collect();
        self.reached.insert(binding, layers.clone());
        for source in self.regions.sources(binding) {
            layers.extend(self.of_value(source));
        }
        self.reached.insert(binding, layers.clone());
        layers
    }
}

#[cfg(test)]
mod tests {
    use super::RegionReach;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::{HeldRole, HeldValue};
    use crate::ownership::loans::holdings::{CaptureLoans, Holdings};
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::value_regions::ValueRegions;

    #[test]
    fn a_value_reaches_the_loans_it_keeps_through_every_value_that_flows_into_it() {
        let (closure, alias) = (BindingId::from_index(1), BindingId::from_index(2));
        let mut regions = ValueRegions::default();
        regions.flow_into(
            closure,
            &Holdings::from(CaptureLoans {
                result_captures: Holdings::from(LoanId::new(0)),
                others: Holdings::from(LoanId::new(1)),
            }),
        );
        regions.flow_into(alias, &Holdings::from(HeldValue::of(closure)));
        regions.flow_into(alias, &Holdings::from(HeldValue::of(alias)));
        let reached = |held: HeldValue| RegionReach::new(&regions).loans_of(&Holdings::from(held));
        assert_eq!(
            reached(HeldValue::of(alias)),
            [LoanId::new(0), LoanId::new(1)]
        );
        assert_eq!(
            reached(HeldValue::of(alias).narrowed(KeptCaptures::ResultCaptures)),
            [LoanId::new(0)]
        );
        assert!(reached(HeldValue::of(alias).narrowed(KeptCaptures::Nothing)).is_empty());
        assert!(reached(HeldRole::CallResult.of(closure)).is_empty());
    }
}
