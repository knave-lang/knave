use super::call_site::CallSite;
use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use crate::ownership::loan_slots::StoredParts;
use crate::types::{ChangedRoot, TypedArgument};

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

    pub fn closures(&self, called: &Holdings, passed: &[PassedHoldings]) -> Holdings {
        (self.site.arguments().iter().zip(passed))
            .filter(|(argument, _)| self.is_a_closure(argument))
            .map(|(_, passed)| passed.received().into_owned())
            .fold(called.clone(), Holdings::merged)
    }

    fn is_a_closure(&self, argument: &TypedArgument) -> bool {
        let holding = &self.rules.types().borrow_holding;
        holding.can_keep_a_closure(&argument.value.ty)
    }

    fn can_store_into(&self, position: usize) -> bool {
        let argument = &self.site.arguments()[position];
        let holder = StoredParts::behind_references(&argument.value.ty);
        ChangedRoot::takes_mutably(argument, self.site.parameter(position))
            && self.rules.types().borrow_holding.include(holder)
    }

    fn another_holds_a_borrow(passed: &[PassedHoldings], target: usize) -> bool {
        (passed.iter().enumerate())
            .any(|(position, passed)| position != target && !passed.is_empty())
    }
}
