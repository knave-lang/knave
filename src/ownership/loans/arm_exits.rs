use super::arm_exit::ArmExit;
use super::discarded_arms::DiscardedArms;
use super::loan_table::LoanTable;
use super::outlived_binder::OutlivedBinder;
use super::value_regions::ValueRegions;
use crate::types::TypedBlock;

#[derive(Default)]
pub struct ArmExits<'w> {
    discarded: DiscardedArms,
    left: Vec<ArmExit<'w>>,
}

impl<'w> ArmExits<'w> {
    pub fn discard_leading_values(&mut self, block: &TypedBlock) {
        self.discarded.discard_leading_values(block);
    }

    pub fn leave(&mut self, exit: ArmExit<'w>) {
        if !(exit.holds_nothing() || self.discarded.include(exit.arm())) {
            self.left.push(exit);
        }
    }

    pub fn outlived_binders(
        &self,
        regions: &ValueRegions,
        loans: &LoanTable,
    ) -> Vec<OutlivedBinder<'w>> {
        (self.left.iter())
            .flat_map(|exit| exit.outlived_binders(regions, loans))
            .collect()
    }
}
