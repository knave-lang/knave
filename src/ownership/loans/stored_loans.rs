use std::collections::BTreeSet;

use super::held_value::HeldValue;
use super::holders_by_loan::HoldersByLoan;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loans_beside_closures::LoansBesideClosures;
use super::receiving_call::ReceivingCall;
use super::storing_locals::StoringLocals;
use super::value_regions::ValueRegions;
use super::walked_body::WalkedBody;
use crate::core::BindingId;

pub struct StoredLoans<'b> {
    body: &'b WalkedBody<'b>,
    regions: ValueRegions,
}

impl<'b> StoredLoans<'b> {
    pub fn of(body: &'b WalkedBody<'_>) -> Self {
        Self {
            body,
            regions: body.regions.clone(),
        }
    }

    pub fn held_after_flowing_into(mut self, storing: &StoringLocals) -> LoansBesideClosures<'b> {
        while self.grow(storing) {}
        LoansBesideClosures {
            graph: &self.body.graph,
            loans: &self.body.loans,
            calls: (self.body.receipts.calls().iter())
                .map(|call| (call, self.received_by(call)))
                .collect(),
            temporaries: (self.body.receipts.temporaries().iter())
                .map(|temporary| (temporary, self.regions.of_holdings(&temporary.held)))
                .collect(),
            holders: HoldersByLoan::of(&self.regions),
            returned: self.regions.of_holdings(&self.body.exits.returned),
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
        (self.body.receipts.calls().iter())
            .flat_map(|call| self.stored_among(&self.received_by(call), storing))
            .collect()
    }

    fn stored_among(
        &self,
        met: &BTreeSet<LoanId>,
        storing: &StoringLocals,
    ) -> Vec<(BindingId, LoanId)> {
        let stores: BTreeSet<BindingId> = (met.iter())
            .filter(|loan| storing.may_store_through(self.body.loans.loan(**loan)))
            .map(|loan| self.lender_of(*loan))
            .collect();
        (stores.into_iter())
            .flat_map(|local| met.iter().map(move |loan| (local, *loan)))
            .filter(|(local, loan)| self.lender_of(*loan) != *local)
            .collect()
    }

    fn lender_of(&self, loan: LoanId) -> BindingId {
        self.body.loans.loan(loan).lending().lent().root()
    }

    fn received_by(&self, call: &ReceivingCall) -> BTreeSet<LoanId> {
        let facts = self.body.graph.facts(call.made_at());
        let passed = (facts.used_values())
            .map(|value| Holdings::from(HeldValue::of(value)))
            .fold(call.called(), Holdings::merged);
        let mut received = self.regions.of_holdings(&passed);
        received.extend(facts.received());
        received
    }
}
