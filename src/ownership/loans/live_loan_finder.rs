use super::body_record::BodyRecord;
use super::holders_by_loan::HoldersByLoan;
use super::live_loan::LiveLoan;
use super::live_values::LiveValues;
use super::loan_holder::LoanHolder;
use super::loan_id::LoanId;
use super::loan_reach::LoanReach;
use super::loans_by_root::LoansByRoot;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_id::PointId;
use super::result_loans::ResultLoans;
use crate::core::BindingId;

pub struct LiveLoanFinder<'b> {
    record: &'b BodyRecord<'b>,
    values: LiveValues,
    result: ResultLoans,
    lent: LoansByRoot,
    holders: HoldersByLoan,
}

impl<'b> LiveLoanFinder<'b> {
    pub fn of(record: &'b BodyRecord<'b>) -> Self {
        let returned = record.regions.of_holdings(&record.returned);
        let holders = HoldersByLoan::of(&record.regions);
        Self {
            record,
            values: LiveValues::of(
                &record.graph,
                &record.outlived.overwritten,
                holders.holding_values(),
            ),
            result: ResultLoans::of(&record.graph, &record.loans, &returned),
            lent: LoansByRoot::of(&record.loans),
            holders,
        }
    }

    pub fn lent_from(&self, root: BindingId) -> &[LoanId] {
        self.lent.lent_from(root)
    }

    pub fn listed(
        &self,
        candidates: impl Iterator<Item = LoanId>,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
    ) -> Vec<LiveLoan<'b>> {
        let mut live: Vec<_> = candidates
            .filter(|loan| !access.is_lent_as(*loan))
            .filter_map(|loan| {
                Some(LiveLoan::new(
                    self.record.loans.loan(loan).lending()?,
                    self.holder(loan, facts)?,
                ))
            })
            .collect();
        live.sort_by_key(LiveLoan::source_order);
        live
    }

    pub fn holder(&self, loan: LoanId, facts: &PointFacts<'_>) -> Option<LoanHolder> {
        let point = facts.point();
        self.value_holding(loan, point)
            .map(LoanHolder::Value)
            .or_else(|| facts.received().contains(&loan).then_some(LoanHolder::Call))
            .or_else(|| {
                self.result
                    .holds_at(loan, point)
                    .then_some(LoanHolder::Result)
            })
    }

    pub fn value_holding(&self, loan: LoanId, point: PointId) -> Option<BindingId> {
        self.holders
            .holders(loan)
            .filter(|(value, held)| self.values.holds_before(point, *value, *held))
            .map(|(value, _)| value)
            .find(|value| LoanReach::new(self.record, loan).reaches(point, *value))
    }
}
