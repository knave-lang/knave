use super::lending::Lending;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_names::LoanNames;
use super::place_access::PlaceAccess;
use super::point_graph::PointGraph;
use super::point_id::PointId;

#[derive(Clone)]
pub struct LiveLoan<'b> {
    lending: &'b Lending,
    holder: LoanHolder,
}

impl<'b> LiveLoan<'b> {
    pub fn new(lending: &'b Lending, holder: LoanHolder) -> Self {
        Self { lending, holder }
    }

    pub fn conflict_with(
        &self,
        access: &'b PlaceAccess,
        at: PointId,
        graph: &PointGraph,
    ) -> Option<LoanConflict<'b>> {
        let conflict = LoanConflict::found(access, self.lending, self.holder)?;
        let later_use = self
            .holder
            .value()
            .and_then(|value| graph.first_use_after(at, value));
        Some(conflict.used_later_at(later_use))
    }

    pub fn source_order(&self) -> (usize, usize) {
        self.lending.source_order()
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        format!(
            "{}, {}",
            self.lending.written(names),
            self.holder.written(names)
        )
    }
}
