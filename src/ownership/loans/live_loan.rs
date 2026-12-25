use super::later_use::LaterUse;
use super::loan::Loan;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_names::LoanNames;
use super::place_access::PlaceAccess;
use super::point_graph::PointGraph;
use super::point_id::PointId;

#[derive(Clone)]
pub struct LiveLoan<'b> {
    loan: &'b Loan,
    holder: LoanHolder,
}

impl<'b> LiveLoan<'b> {
    pub fn new(loan: &'b Loan, holder: LoanHolder) -> Self {
        Self { loan, holder }
    }

    pub fn conflict_with(
        &self,
        access: &'b PlaceAccess,
        at: PointId,
        graph: &PointGraph,
    ) -> Option<LoanConflict<'b>> {
        let conflict = LoanConflict::found(access, self.loan.lending(), self.holder)?;
        let later_use = self
            .holder
            .value()
            .and_then(|value| graph.later_use(at, value));
        let outlives_the_drop = matches!(later_use, Some(LaterUse::Dropped))
            && !self.loan.lending().lent().is_captured();
        (!outlives_the_drop).then(|| conflict.used_later(later_use))
    }

    pub fn source_order(&self) -> (usize, usize) {
        self.loan.source_order()
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        format!(
            "{}, {}",
            self.loan.written(names),
            self.holder.written(names)
        )
    }
}
