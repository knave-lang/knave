use super::loan::Loan;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_names::LoanNames;
use super::place_access::PlaceAccess;
use super::point_graph::PointGraph;
use super::point_id::PointId;

use crate::core::BindingId;
use crate::source::Span;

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
        let later_use = (self.holder.value()).and_then(|value| Self::use_after(graph, at, value));
        Some(conflict.used_later_at(later_use))
    }

    fn use_after(graph: &PointGraph, at: PointId, value: BindingId) -> Option<Span> {
        graph.first_after(
            at,
            |facts| {
                (facts.used().iter())
                    .find(|used| used.value.binding() == value)
                    .map(|used| used.span)
            },
            |_| false,
        )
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
