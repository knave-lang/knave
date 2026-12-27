use super::holdings::Holdings;
use super::lent_place::LentPlace;
use super::loan_table::LoanTable;
use super::outlived_binder::OutlivedBinder;
use super::value_regions::ValueRegions;
use crate::types::{TypedArm, TypedBinder, TypedExpr, TypedPatternKind};

pub struct ArmExit<'w> {
    arm: &'w TypedArm,
    matched: &'w TypedExpr,
    held: Holdings,
}

impl<'w> ArmExit<'w> {
    pub fn new(arm: &'w TypedArm, matched: &'w TypedExpr, held: Holdings) -> Self {
        Self { arm, matched, held }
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
        (self.stored_binders().into_iter())
            .filter(|binder| lent.iter().any(|place| place.needs(binder)))
            .map(|binder| OutlivedBinder::new(binder, &self.arm.body))
            .collect()
    }

    fn stored_binders(&self) -> Vec<&'w TypedBinder> {
        let binds_the_whole = matches!(self.arm.pattern.kind, TypedPatternKind::Bind(_));
        if binds_the_whole || !self.matched.ty.is_reference() {
            self.arm.pattern.binders()
        } else {
            Vec::new()
        }
    }
}
