use crate::core::BindingId;
use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::losses::Losses;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;
use crate::source::Span;
use crate::types::TypedBinder;

pub struct BindingPoints<'b, 'w> {
    graph: &'b mut ControlFlowGraph,
    regions: &'b mut ValueRegions,
    losses: &'b mut Losses<'w>,
}

impl<'b, 'w> BindingPoints<'b, 'w> {
    pub fn new(
        graph: &'b mut ControlFlowGraph,
        regions: &'b mut ValueRegions,
        losses: &'b mut Losses<'w>,
    ) -> Self {
        Self {
            graph,
            regions,
            losses,
        }
    }

    pub fn read(&mut self, at: PointId, binding: BindingId, span: Span) -> PointId {
        let point = self.graph.join(&[at]);
        self.graph.using(point, binding, span);
        point
    }

    pub fn define(&mut self, point: PointId, binder: &TypedBinder, held: &Holdings) {
        self.graph.define(point, binder.binding);
        self.regions.flow_into(binder.binding, held);
        self.losses.awaited.bind(binder.binding, held);
        let lost = held.lost();
        if !lost.is_empty() {
            (self.losses.defined.entry(binder.binding).or_default()).extend(lost);
        }
    }
}
