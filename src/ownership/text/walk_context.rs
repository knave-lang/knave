use super::flow_graph::FlowGraph;
use super::need::Need;
use super::node_id::NodeId;
use super::slot::Slot;
use super::slot_reads::SlotReads;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::walk_scope::WalkScope;

pub struct WalkContext<'w, 'p> {
    scope: WalkScope<'w, 'p>,
    graph: &'w mut FlowGraph,
}

impl<'w, 'p> WalkContext<'w, 'p> {
    pub fn new(scope: WalkScope<'w, 'p>, graph: &'w mut FlowGraph) -> Self {
        Self { scope, graph }
    }

    pub fn scope(&self) -> WalkScope<'w, 'p> {
        self.scope
    }

    pub fn receive(&mut self, slot: &Slot, value: &TextValue) {
        self.graph.receive(slot, value, self.scope.origin());
    }

    pub fn node(&mut self, slot: Slot) -> NodeId {
        self.graph.node(slot)
    }

    pub fn unite(&mut self, first: NodeId, second: NodeId) {
        self.graph.unite(first, second);
    }

    pub fn require(&mut self, node: NodeId, need: Need) {
        let slot = self.graph.slot(node).clone();
        self.graph.require(slot, need);
    }

    pub fn read(&mut self, base: &Slot, read: TextRead<'_>) -> TextValue {
        SlotReads::new(self.graph).read(base, read)
    }
}
