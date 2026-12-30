pub mod element_flows;
pub mod element_marks;
pub mod slot_nodes;

use super::flow::Flow;
use super::flow_graph::element_flows::ElementFlows;
use super::flow_graph::element_marks::ElementMarks;
use super::flow_graph::slot_nodes::SlotNodes;
use super::flow_origin::FlowOrigin;
use super::slot::Slot;
use super::text_value::TextValue;
use super::type_path::TypePath;

#[derive(Clone, Default)]
pub struct FlowGraph {
    nodes: SlotNodes,
    flows: Vec<Flow>,
    elements: ElementFlows,
}

impl FlowGraph {
    pub fn receive(&mut self, slot: &Slot, value: &TextValue, origin: FlowOrigin) {
        let target = self.nodes.node(slot.clone());
        for (source, transfer, span) in value.sources() {
            self.flows.push(Flow {
                source: *source,
                target,
                transfer: *transfer,
                span: *span,
                origin,
            });
        }
        for (path, nested) in value.nested() {
            let inner = self.nodes.node(slot.nested(path));
            self.nodes.unite(inner, *nested);
        }
    }

    pub fn receive_element(
        &mut self,
        (parameter, path): (&Slot, &TypePath),
        value: &TextValue,
        origin: FlowOrigin,
    ) {
        let element = parameter.nested(path);
        let before = self.flows.len();
        self.receive(&element, value, origin);
        let node = self.nodes.node(element);
        self.elements.pass(node, before..self.flows.len());
        if parameter.is_whole() {
            self.elements.declare(node);
        }
    }

    pub fn marks_mut(&mut self) -> &mut ElementMarks {
        self.elements.marks_mut()
    }

    pub fn nodes(&self) -> &SlotNodes {
        &self.nodes
    }

    pub fn nodes_mut(&mut self) -> &mut SlotNodes {
        &mut self.nodes
    }

    pub fn elements(&self) -> &ElementFlows {
        &self.elements
    }

    pub fn flows(&self) -> &[Flow] {
        &self.flows
    }
}
