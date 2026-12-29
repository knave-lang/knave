use rustc_hash::FxHashMap;

use super::ValueRegions;
use crate::core::BindingId;
use crate::ownership::loans::held_value::{HeldRole, HeldValue};
use crate::ownership::loans::loan_id::LoanId;

pub struct UnenclosedRegions {
    regions: Option<ValueRegions>,
}

impl UnenclosedRegions {
    pub fn of(unresolved: &ValueRegions) -> Self {
        let mut sources = unresolved.sources.values().flatten();
        let regions = sources
            .any(Self::is_enclosed)
            .then(|| Self::without_enclosed_values(unresolved).resolved());
        Self { regions }
    }

    pub fn may_hold(&self, value: BindingId, loan: LoanId) -> bool {
        self.regions.as_ref().is_none_or(|regions| {
            (regions.loans.get(&value))
                .is_some_and(|layers| layers.loans().any(|(_, held)| held == loan))
        })
    }

    fn is_enclosed(value: &HeldValue) -> bool {
        value.role() == HeldRole::Enclosed
    }

    fn without_enclosed_values(unresolved: &ValueRegions) -> ValueRegions {
        let sources: FxHashMap<_, _> = (unresolved.sources.iter())
            .map(|(binding, sources)| {
                let kept = sources.iter().filter(|value| !Self::is_enclosed(value));
                (*binding, kept.copied().collect())
            })
            .collect();
        ValueRegions {
            loans: unresolved.loans.clone(),
            sources,
            captures: unresolved.captures.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UnenclosedRegions;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::{EnclosedValues, Holdings};
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::value_regions::ValueRegions;

    #[test]
    fn an_enclosed_value_gives_its_holder_no_loan() {
        let [lender, alias, result] = [1, 2, 3].map(BindingId::from_index);
        let loan = LoanId::new(0);
        let lent = Holdings::from(HeldValue::of(lender));
        let mut regions = ValueRegions::default();
        regions.flow_into(lender, &Holdings::from(loan));
        regions.flow_into(alias, &lent);
        regions.flow_into(result, &Holdings::from(EnclosedValues(lent)));
        let unenclosed = UnenclosedRegions::of(&regions);
        let holders = [lender, alias, result].map(|value| unenclosed.may_hold(value, loan));
        assert_eq!(holders, [true, true, false]);
        assert!(regions.resolved().held().any(|held| held == (result, loan)));
    }

    #[test]
    fn a_value_that_also_flows_directly_gives_its_holder_the_loan() {
        let [lender, holder] = [1, 2].map(BindingId::from_index);
        let loan = LoanId::new(0);
        let direct = Holdings::from(HeldValue::of(lender));
        let mut regions = ValueRegions::default();
        regions.flow_into(lender, &Holdings::from(loan));
        regions.flow_into(
            holder,
            &Holdings::from(EnclosedValues(direct.clone())).merged(direct),
        );
        assert!(UnenclosedRegions::of(&regions).may_hold(holder, loan));
    }
}
