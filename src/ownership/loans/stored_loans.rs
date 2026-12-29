use std::collections::BTreeSet;

use super::body_record::BodyRecord;
use super::held_value::HeldValue;
use super::holders_by_loan::HoldersByLoan;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loans_beside_closures::LoansBesideClosures;
use super::point_graph::PointGraph;
use super::receiving_call::ReceivingCall;
use super::storing_locals::StoringLocals;
use super::value_regions::ValueRegions;
use crate::core::BindingId;
use crate::ownership::loan_slots::Slot;

pub struct StoredLoans<'b> {
    graph: &'b PointGraph,
    record: &'b BodyRecord<'b>,
    regions: ValueRegions,
}

impl<'b> StoredLoans<'b> {
    pub fn new(graph: &'b PointGraph, record: &'b BodyRecord<'_>) -> Self {
        Self {
            graph,
            record,
            regions: record.regions.clone(),
        }
    }

    pub fn held_after_flowing_into(mut self, storing: &StoringLocals) -> LoansBesideClosures<'b> {
        while self.grow(storing) {}
        LoansBesideClosures {
            graph: self.graph,
            loans: &self.record.loans,
            calls: (self.record.receipts.calls().iter())
                .map(|call| (call, self.received_by(call)))
                .collect(),
            temporaries: (self.record.receipts.temporaries().iter())
                .map(|temporary| (temporary, self.regions.of_holdings(&temporary.held)))
                .collect(),
            holders: HoldersByLoan::of(self.regions.held()),
        }
    }

    fn grow(&mut self, storing: &StoringLocals) -> bool {
        let mut grew = false;
        for (local, loan) in self.stored(storing) {
            if !self.holds_anywhere(local, loan) {
                self.regions
                    .flow_into(local, &(Slot::ANYWHERE, loan).into());
                grew = true;
            }
        }
        self.regions = std::mem::take(&mut self.regions).resolved();
        grew
    }

    fn holds_anywhere(&self, local: BindingId, loan: LoanId) -> bool {
        (self.regions.slotted(&HeldValue::of(local).into()))
            .any(|held| held == (Slot::ANYWHERE, loan))
    }

    fn stored(&self, storing: &StoringLocals) -> Vec<(BindingId, LoanId)> {
        (self.record.receipts.calls().iter())
            .flat_map(|call| self.stored_among(&self.received_by(call), storing))
            .collect()
    }

    fn stored_among(
        &self,
        met: &BTreeSet<LoanId>,
        storing: &StoringLocals,
    ) -> Vec<(BindingId, LoanId)> {
        let stores: BTreeSet<BindingId> = (met.iter())
            .filter(|loan| storing.may_store_through(self.record.loans.loan(**loan)))
            .map(|loan| self.lender_of(*loan))
            .collect();
        (stores.into_iter())
            .flat_map(|local| met.iter().map(move |loan| (local, *loan)))
            .filter(|(local, loan)| self.lender_of(*loan) != *local)
            .collect()
    }

    fn lender_of(&self, loan: LoanId) -> BindingId {
        self.record.loans.loan(loan).lending().lent().root()
    }

    fn received_by(&self, call: &ReceivingCall) -> BTreeSet<LoanId> {
        let facts = self.graph.facts(call.made_at());
        let passed = (facts.used().iter())
            .map(|used| Holdings::from(HeldValue::of(used.binding)))
            .fold(call.called(), Holdings::merged);
        let mut received = self.regions.of_holdings(&passed);
        received.extend(facts.received());
        received
    }
}
