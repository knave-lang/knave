use std::cmp::Reverse;

use super::borrow_origin::BorrowOrigin;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::layer_marks::LayerMarks;
use super::loan_layer::LoanLayer;
use super::loan_table::LoanTable;
use super::recorded_loan::RecordedLoan;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct ValueOrigins<'b> {
    loans: &'b LoanTable<'b>,
    regions: &'b ValueRegions<'b>,
    returned: &'b Holdings,
}

impl<'b> ValueOrigins<'b> {
    pub fn new(
        loans: &'b LoanTable<'b>,
        regions: &'b ValueRegions<'b>,
        returned: &'b Holdings,
    ) -> Self {
        Self {
            loans,
            regions,
            returned,
        }
    }

    pub fn of_result(&self) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(self.returned);
        origins.extend(Self::widest_first(self.returned.values()).map(BorrowOrigin::Held));
        origins
    }

    pub fn of_binding(&self, binding: BindingId, kept: KeptCaptures) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(&Holdings::from(HeldValue::of(binding)).narrowed(kept));
        let sources = Self::widest_first(self.regions.sources().of(binding));
        origins.extend(
            sources
                .filter_map(|source| Some(source.keeping(source.kept().narrowed(kept)?)))
                .map(BorrowOrigin::Held),
        );
        origins
    }

    pub fn escapes(&self) -> Vec<(LoanLayer, &'b RecordedLoan<'b>)> {
        self.regions
            .layers_of_holdings(self.returned)
            .map(|(layer, loan)| (layer, self.loans.recorded(loan)))
            .collect()
    }

    pub fn captures(&self, binding: BindingId) -> bool {
        !self.regions.sources().defines(binding)
    }

    fn widest_first(values: impl Iterator<Item = HeldValue>) -> impl Iterator<Item = HeldValue> {
        let mut values: Vec<HeldValue> = values.collect();
        values.sort_by_key(|value| Reverse(value.steps().placement().reach()));
        values.into_iter()
    }

    fn lent(&self, held: &Holdings) -> Vec<BorrowOrigin> {
        self.regions
            .layers_of_holdings(held)
            .filter(|(layer, _)| LayerMarks::from(*layer).place_the_loan())
            .filter_map(|(layer, loan)| Some((layer, self.loans.place_loan(loan)?)))
            .flat_map(|(layer, loan)| {
                let root = loan.lending().lent().root();
                let depths = layer.depths().depths();
                depths.map(move |depth| BorrowOrigin::Lent(root, depth))
            })
            .collect()
    }
}
