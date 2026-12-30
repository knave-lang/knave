use super::flow_graph::FlowGraph;
use super::flow_graph::element_marks::ElementMarks;
use super::flow_graph::slot_nodes::SlotNodes;
use super::slot::Slot;
use super::slot_reads::SlotReads;
use super::text_read::TextRead;
use super::text_value::TextValue;
use super::type_path::TypePath;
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

    pub fn receive_element(&mut self, element: (&Slot, &TypePath), value: &TextValue) {
        (self.graph).receive_element(element, value, self.scope.origin());
    }

    pub fn marks(&mut self) -> &mut ElementMarks {
        self.graph.marks_mut()
    }

    pub fn nodes(&mut self) -> &mut SlotNodes {
        self.graph.nodes_mut()
    }

    pub fn read(&mut self, base: &Slot, read: TextRead<'_>) -> TextValue {
        SlotReads::new(self.graph).read(base, read)
    }
}
