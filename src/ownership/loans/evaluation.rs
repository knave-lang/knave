use super::control_flow_graph::ControlFlowGraph;
use super::dropped_value::DroppedValue;
use super::holdings::Holdings;
use super::leaving_value::LeavingValue;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_id::PointId;
use super::scoped_regions::ScopedRegions;
use crate::core::BindingId;
use crate::source::Span;

pub struct Evaluation<'g> {
    graph: &'g mut ControlFlowGraph,
    regions: &'g mut ScopedRegions,
    loans: &'g LoanTable,
}

impl<'g> Evaluation<'g> {
    pub fn new(
        graph: &'g mut ControlFlowGraph,
        regions: &'g mut ScopedRegions,
        loans: &'g LoanTable,
    ) -> Self {
        Self {
            graph,
            regions,
            loans,
        }
    }

    pub fn loans(&self) -> &'g LoanTable {
        self.loans
    }

    pub fn next_point(&self) -> PointId {
        self.graph.upcoming()
    }

    pub fn keep_closures_since(&mut self, first: PointId, held: &Holdings) {
        let ended = self.regions.loans_of_ended(held);
        if held.captures().is_empty() && ended.is_empty() {
            return;
        }
        for point in first.until(self.graph.upcoming()) {
            self.graph.receive(point, held.captures().loans());
            self.graph.receive(point, ended.iter().copied());
        }
    }

    pub fn use_value(&mut self, point: PointId, value: BindingId, span: Span) {
        self.graph.values().using(point, value, span);
    }

    pub fn drop_opaque_holders(&mut self, holders: &[DroppedValue], at: PointId) -> PointId {
        if holders.is_empty() {
            return at;
        }
        let end = self.graph.join(&[at]);
        for holder in holders {
            self.graph.values().drop_at(end, *holder);
        }
        end
    }

    pub fn end_scope(
        &mut self,
        point: PointId,
        owned: impl IntoIterator<Item = BindingId>,
        value: &LeavingValue<'_>,
    ) {
        let used = match value {
            LeavingValue::Used(held) => self.regions.loans_of(held),
            LeavingValue::Dropped(held) => self.loans_kept_until_a_drop(held),
        };
        self.graph.receive(point, used);
        for binding in owned {
            self.regions.end(binding);
        }
    }

    fn loans_kept_until_a_drop(&mut self, held: &Holdings) -> Vec<LoanId> {
        let results = self.graph.values().closures().results();
        let hidden = self.regions.loans_of(results.held());
        let mut loans = self.regions.loans_of(held);
        loans.retain(|loan| hidden.contains(loan));
        loans
    }
}
