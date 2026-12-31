use std::ops::ControlFlow;

use super::drop_place::DropPlace;
use super::drop_search::DropSearch;
use super::dropped_loans::DroppedLoans;
use super::value_events::ValueEvents;
use crate::core::BindingId;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::source::Span;

pub struct LaterUses<'b> {
    graph: &'b PointGraph,
    drops: DropSearch<'b>,
    dropped: &'b DroppedLoans<'b>,
}

impl<'b> LaterUses<'b> {
    pub fn new(
        graph: &'b PointGraph,
        events: &'b ValueEvents,
        dropped: &'b DroppedLoans<'b>,
    ) -> Self {
        Self {
            graph,
            drops: DropSearch::new(graph, events),
            dropped,
        }
    }

    pub fn first_use_after(&self, point: PointId, value: BindingId) -> Option<Span> {
        let after = self.graph.facts(point).successors();
        (self.graph).first_met_from(after, |point| match self.graph.facts(point).use_of(value) {
            Some(span) => ControlFlow::Break(Some(span)),
            None => ControlFlow::Continue(()),
        })
    }

    pub fn first_drop_from(&self, point: PointId, value: BindingId) -> Option<DropPlace> {
        self.drops.first_from(point, value)
    }

    pub fn holder_after(&self, point: PointId, (loan, holder): (LoanId, LoanHolder)) -> LoanHolder {
        match holder.value() {
            Some(value) if self.replaces_next(point, value) && self.drops(point, loan, value) => {
                LoanHolder::Dropped(value)
            }
            _ => holder,
        }
    }

    fn replaces_next(&self, point: PointId, value: BindingId) -> bool {
        match self.first_drop_from(point, value) {
            Some(DropPlace::Assignment(replaced)) => {
                self.first_use_after(point, value) == Some(replaced)
            }
            _ => false,
        }
    }

    fn drops(&self, point: PointId, loan: LoanId, value: BindingId) -> bool {
        self.dropped.value_dropped_after(point, loan) == Some(value)
    }
}
