use std::cmp::Reverse;

use super::body_exits::BodyExits;
use super::borrow_origin::BorrowOrigin;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::lent_place::LentPlace;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::opaque_results::OpaqueResults;
use super::outlived_binder::OutlivedBinder;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct ValueOrigins<'b> {
    loans: &'b LoanTable,
    regions: &'b ValueRegions,
    exits: &'b BodyExits<'b>,
    called: Option<&'b OpaqueResults>,
}

impl<'b> ValueOrigins<'b> {
    pub fn new(loans: &'b LoanTable, regions: &'b ValueRegions, exits: &'b BodyExits<'b>) -> Self {
        Self {
            loans,
            regions,
            exits,
            called: None,
        }
    }

    pub fn beside_calls_of(self, called: &'b OpaqueResults) -> Self {
        Self {
            called: Some(called),
            ..self
        }
    }

    pub fn returned_places(&self) -> Vec<LentPlace<'b>> {
        self.regions
            .of_holdings(&self.exits.returned)
            .into_iter()
            .filter(|loan| !self.is_lent_by_a_call(*loan))
            .map(|loan| self.place(loan))
            .collect()
    }

    fn is_lent_by_a_call(&self, loan: LoanId) -> bool {
        self.called
            .is_some_and(|called| called.are_lent_by_a_call(loan))
    }

    pub fn outlived_arm_binders(&self) -> impl Iterator<Item = OutlivedBinder<'b>> + '_ {
        (self.exits.arms.iter()).flat_map(|arm| arm.outlived_binders(self.regions, self.loans))
    }

    pub fn of_result(&self) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(&self.exits.returned);
        origins.extend(Self::widest_first(self.exits.returned.values()).map(BorrowOrigin::Held));
        origins
    }

    pub fn of_binding(&self, binding: BindingId, kept: KeptCaptures) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(&Holdings::from(HeldValue::of(binding).narrowed(kept)));
        let sources = Self::widest_first(self.regions.sources(binding));
        origins.extend(sources.map(|source| BorrowOrigin::Held(source.narrowed(kept))));
        origins
    }

    fn widest_first(values: impl Iterator<Item = HeldValue>) -> impl Iterator<Item = HeldValue> {
        let mut values: Vec<HeldValue> = values.collect();
        values.sort_by_key(|value| Reverse(value.placement().reach()));
        values.into_iter()
    }

    fn lent(&self, held: &Holdings) -> Vec<BorrowOrigin> {
        self.regions
            .layered(held)
            .map(|(depth, loan)| BorrowOrigin::Lent(self.place(loan).root(), depth))
            .collect()
    }

    fn place(&self, loan: LoanId) -> LentPlace<'b> {
        self.loans.loan(loan).lending().lent()
    }
}
