use super::call_site::CallSite;
use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use crate::ownership::loan_slots::StoredParts;
use crate::types::ChangedRoot;

pub struct StoredBorrows<'c> {
    site: &'c CallSite<'c>,
    rules: &'c LoanRules<'c>,
}

impl<'c> StoredBorrows<'c> {
    pub fn new(site: &'c CallSite<'c>, rules: &'c LoanRules<'c>) -> Self {
        Self { site, rules }
    }

    pub fn targets(&self, called: &Holdings, passed: &[PassedHoldings]) -> Vec<Holdings> {
        (0..passed.len())
            .filter(|position| self.can_store_into(*position))
            .filter(|target| !called.is_empty() || Self::another_holds_a_borrow(passed, *target))
            .map(|target| passed[target].received().into_owned())
            .collect()
    }

    fn can_store_into(&self, position: usize) -> bool {
        let argument = &self.site.arguments()[position];
        let holder = StoredParts::behind_references(&argument.value.ty);
        ChangedRoot::takes_mutably(argument, self.site.parameter(position))
            && self.rules.borrow_holding_types().include(holder)
    }

    fn another_holds_a_borrow(passed: &[PassedHoldings], target: usize) -> bool {
        (passed.iter().enumerate())
            .any(|(position, passed)| position != target && !passed.is_empty())
    }
}
