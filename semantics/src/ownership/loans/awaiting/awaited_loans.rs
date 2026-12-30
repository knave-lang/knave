use crate::core::BindingId;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_table::LoanTable;
use crate::ownership::loans::value_regions::ValueRegions;
use crate::ownership::loans::waiting::CallWait;

#[derive(Default)]
pub struct AwaitedLoans {
    bound: Vec<(BindingId, Holdings)>,
    waits: Vec<(CallWait, Holdings)>,
}

impl AwaitedLoans {
    pub fn bind(&mut self, binding: BindingId, held: &Holdings) {
        if !held.awaited().is_empty() {
            self.bound
                .push((binding, Self::followed_until_a_call(held)));
        }
    }

    pub fn wait(&mut self, wait: CallWait, passed: &Holdings) {
        if !passed.awaited().is_empty() || self.may_reach(passed) {
            self.waits.push((wait, Self::followed_until_a_call(passed)));
        }
    }

    pub fn pass_over_each_wait(&self, loans: &mut LoanTable, regions: &ValueRegions) {
        if self.waits.is_empty() {
            return;
        }
        let regions = self.with_each_binding(regions);
        for (wait, held) in &self.waits {
            for loan in regions.of_holdings(held) {
                loans.loan_mut(loan).life_mut().pass_over(*wait);
            }
        }
    }

    fn may_reach(&self, passed: &Holdings) -> bool {
        !self.bound.is_empty() && passed.known().values().next().is_some()
    }

    fn followed_until_a_call(held: &Holdings) -> Holdings {
        held.awaited().joined_with(held.known()).into()
    }

    fn with_each_binding(&self, regions: &ValueRegions) -> ValueRegions {
        let mut regions = regions.clone();
        for (binding, held) in &self.bound {
            regions.flow_into(*binding, held);
        }
        regions.resolved()
    }
}
