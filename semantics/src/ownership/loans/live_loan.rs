use super::drops::LaterUses;
use super::loan::Loan;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_id::LoanId;
use super::loan_names::LoanNames;
use super::place_access::PlaceAccess;
use super::point_id::PointId;

#[derive(Clone)]
pub struct LiveLoan<'b> {
    loan: &'b Loan,
    held: (LoanId, LoanHolder),
}

impl<'b> LiveLoan<'b> {
    pub fn new(loan: &'b Loan, held: (LoanId, LoanHolder)) -> Self {
        Self { loan, held }
    }

    pub fn conflict_with(
        &self,
        access: &'b PlaceAccess,
        at: PointId,
        later: &LaterUses<'_>,
    ) -> Option<LoanConflict<'b>> {
        let holder = later.holder_after(at, self.held);
        let conflict = LoanConflict::found(access, self.loan.lending(), holder)?;
        let used = (holder.value()).and_then(|value| later.first_use_after(at, value));
        let dropped = (holder.dropped()).and_then(|value| later.first_drop_from(at, value));
        Some(conflict.used_later_at(used).dropped_later_at(dropped))
    }

    pub fn source_order(&self) -> (usize, usize) {
        self.loan.source_order()
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        let (_, holder) = self.held;
        format!("{}, {}", self.loan.written(names), holder.written(names))
    }
}
