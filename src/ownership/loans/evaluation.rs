use super::control_flow_graph::ControlFlowGraph;
use super::dropped_value::DroppedValue;
use super::holdings::Holdings;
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

    pub fn drop_opaque_holders(&mut self, owned: &[BindingId], at: PointId) -> PointId {
        let holders = self.graph.values().closures();
        let dropped: Vec<DroppedValue> = (owned.iter())
            .filter_map(|binding| {
                let hidden = holders.hidden_from(*binding)?;
                Some(DroppedValue::new(*binding, hidden))
            })
            .collect();
        if dropped.is_empty() {
            return at;
        }
        let end = self.graph.join(&[at]);
        for value in dropped {
            self.graph.values().drop_at(end, value);
        }
        end
    }

    pub fn end_scope(
        &mut self,
        point: PointId,
        owned: impl IntoIterator<Item = BindingId>,
        held: &Holdings,
    ) {
        self.graph.receive(point, self.regions.loans_of(held));
        for binding in owned {
            self.regions.end(binding);
        }
    }
}
