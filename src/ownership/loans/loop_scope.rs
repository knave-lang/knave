use super::control_flow_graph::ControlFlowGraph;
use super::loop_heads::{LoopHead, LoopHeads};
use super::point_id::PointId;

pub struct LoopScope<'b, 'w> {
    graph: &'b mut ControlFlowGraph,
    heads: &'b mut LoopHeads<'w>,
}

impl<'b, 'w> LoopScope<'b, 'w> {
    pub fn new(graph: &'b mut ControlFlowGraph, heads: &'b mut LoopHeads<'w>) -> Self {
        Self { graph, heads }
    }

    pub fn enter(&mut self, head: LoopHead<'w>) {
        self.heads.enter(head);
    }

    pub fn leave(&mut self) {
        self.heads.leave();
    }

    pub fn innermost(&self) -> Option<LoopHead<'w>> {
        self.heads.innermost()
    }

    pub fn return_to_innermost(&mut self, from: PointId) {
        if let Some(innermost) = self.heads.innermost() {
            self.graph.link(from, innermost.point);
        }
    }
}
