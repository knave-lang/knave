use std::cmp::Reverse;

use rustc_hash::FxHashSet;

use super::borrow_origin::BorrowOrigin;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::lent_place::LentPlace;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct ValueOrigins<'b> {
    loans: &'b LoanTable,
    regions: &'b ValueRegions,
    returned: &'b Holdings,
}

impl<'b> ValueOrigins<'b> {
    pub fn new(loans: &'b LoanTable, regions: &'b ValueRegions, returned: &'b Holdings) -> Self {
        Self {
            loans,
            regions,
            returned,
        }
    }

    pub fn returned_places(&self) -> Vec<LentPlace<'b>> {
        self.regions
            .of_holdings(self.returned)
            .into_iter()
            .filter_map(|loan| self.place(loan))
            .collect()
    }

    pub fn returned_roots(&self) -> FxHashSet<BindingId> {
        let mut roots: FxHashSet<BindingId> = (self.regions.reached_from(self.returned))
            .into_iter()
            .collect();
        roots.extend(self.returned_places().iter().map(LentPlace::root));
        roots
    }

    pub fn of_result(&self) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(self.returned);
        origins.extend(Self::widest_first(self.returned.values()).map(BorrowOrigin::Held));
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
            .filter_map(|(depth, loan)| Some(BorrowOrigin::Lent(self.place(loan)?.root(), depth)))
            .collect()
    }

    fn place(&self, loan: LoanId) -> Option<LentPlace<'b>> {
        Some(self.loans.loan(loan).lending()?.lent())
    }
}
