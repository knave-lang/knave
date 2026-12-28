use super::holdings::Holdings;
use super::lent_place::LentPlace;
use super::loan_table::LoanTable;
use super::outlived_binder::OutlivedBinder;
use super::value_regions::ValueRegions;
use crate::types::{TypedArm, TypedMatch};

pub struct ArmExit<'w> {
    arm: &'w TypedArm,
    matched: &'w TypedMatch,
    held: Holdings,
}

impl<'w> ArmExit<'w> {
    pub fn new(arm: &'w TypedArm, matched: &'w TypedMatch, held: Holdings) -> Self {
        Self { arm, matched, held }
    }

    pub fn arm(&self) -> &'w TypedArm {
        self.arm
    }

    pub fn holds_nothing(&self) -> bool {
        self.held == Holdings::default()
    }

    pub fn outlived_binders(
        &self,
        regions: &ValueRegions,
        loans: &LoanTable,
    ) -> Vec<OutlivedBinder<'w>> {
        let leaving = regions.of_holdings(&self.held);
        let lent: Vec<LentPlace<'_>> = (leaving.into_iter())
            .map(|loan| loans.loan(loan).lending().lent())
            .collect();
        (self.matched.stored_binders(self.arm).into_iter())
            .filter(|binder| lent.iter().any(|place| place.needs(binder)))
            .map(|binder| OutlivedBinder::new(binder, self.matched))
            .collect()
    }
}
