use std::collections::BTreeSet;

use super::held_value::HeldValue;
use super::holders_by_loan::HoldersByLoan;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::loans_beside_closures::LoansBesideClosures;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::receiving_call::ReceivingCall;
use super::storing_locals::StoringLocals;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct StoredLoans<'b> {
    pub graph: &'b PointGraph,
    pub loans: &'b LoanTable,
    pub closures_made: Vec<PointId>,
    pub regions: ValueRegions,
    pub returned: &'b Holdings,
}

impl<'b> StoredLoans<'b> {
    pub fn held_after_flowing_into(mut self, storing: &StoringLocals) -> LoansBesideClosures<'b> {
        while self.grow(storing) {}
        LoansBesideClosures {
            graph: self.graph,
            loans: self.loans,
            calls: (self.loans.receipts().calls().iter())
                .map(|call| (call, self.received_by(call)))
                .collect(),
            temporaries: (self.loans.receipts().temporaries().iter())
                .map(|temporary| (temporary, self.regions.of_holdings(&temporary.held)))
                .collect(),
            holders: HoldersByLoan::of(&self.regions),
            returned: self.regions.of_holdings(self.returned),
        }
    }

    fn grow(&mut self, storing: &StoringLocals) -> bool {
        let mut grew = false;
        for (local, loan) in self.stored(storing) {
            grew |= self.regions.store(local, loan);
        }
        self.regions = std::mem::take(&mut self.regions).resolved();
        grew
    }

    fn stored(&self, storing: &StoringLocals) -> Vec<(BindingId, LoanId)> {
        let of_calls = self
            .loans
            .receipts()
            .calls()
            .iter()
            .map(|call| self.received_by(call));
        let of_closures = self.closures_made.iter().map(|made| self.made_at(*made));
        (of_calls.chain(of_closures))
            .flat_map(|met| self.stored_among(&met, storing))
            .collect()
    }

    fn stored_among(
        &self,
        met: &BTreeSet<LoanId>,
        storing: &StoringLocals,
    ) -> Vec<(BindingId, LoanId)> {
        let stores: BTreeSet<BindingId> = (met.iter())
            .filter(|loan| storing.may_store_through(self.loans.loan(**loan)))
            .map(|loan| self.lender_of(*loan))
            .collect();
        (stores.into_iter())
            .flat_map(|local| met.iter().map(move |loan| (local, *loan)))
            .filter(|(local, loan)| self.lender_of(*loan) != *local)
            .collect()
    }

    fn lender_of(&self, loan: LoanId) -> BindingId {
        self.loans.loan(loan).lending().lent().root()
    }

    fn made_at(&self, point: PointId) -> BTreeSet<LoanId> {
        (self.loans.ids())
            .filter(|loan| self.loans.loan(*loan).made_at() == point)
            .collect()
    }

    fn received_by(&self, call: &ReceivingCall) -> BTreeSet<LoanId> {
        let facts = self.graph.facts(call.made);
        let passed = (facts.used_values())
            .map(|value| Holdings::from(HeldValue::of(value)))
            .fold(call.called.clone(), Holdings::merged);
        let mut received = self.regions.of_holdings(&passed);
        received.extend(facts.received());
        received
    }
}
