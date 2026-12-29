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

    pub fn of_result(&self) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(self.returned);
        origins.extend(self.returned.known().values().map(BorrowOrigin::Held));
        origins
    }

    pub fn of_binding(&self, binding: BindingId, kept: KeptCaptures) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(&Holdings::from(HeldValue::of(binding).narrowed(kept)));
        let sources = self.regions.sources(binding);
        origins.extend(sources.map(|source| BorrowOrigin::Held(source.narrowed(kept))));
        origins
    }

    fn lent(&self, held: &Holdings) -> Vec<BorrowOrigin> {
        self.regions
            .slotted(held)
            .filter_map(|(slot, loan)| Some(BorrowOrigin::Lent(self.place(loan)?.root(), slot)))
            .collect()
    }

    fn place(&self, loan: LoanId) -> Option<LentPlace<'b>> {
        Some(self.loans.place(loan)?.lending().lent())
    }
}
