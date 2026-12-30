use rustc_hash::FxHashMap;

use crate::ownership::text::flow_graph::FlowGraph;
use crate::ownership::text::need::Need;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;

pub struct ClassMembers<'g> {
    graph: &'g FlowGraph,
    members: &'g FxHashMap<NodeId, Vec<NodeId>>,
}

impl<'g> ClassMembers<'g> {
    pub fn of(graph: &'g FlowGraph) -> Self {
        Self {
            graph,
            members: graph.nodes().partition().classes(),
        }
    }

    pub fn classes(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.members.keys().copied()
    }

    pub fn nodes(&self, class: NodeId) -> &'g [NodeId] {
        self.members.get(&class).map_or(&[], Vec::as_slice)
    }

    pub fn slots(&self, class: NodeId) -> impl Iterator<Item = &'g Slot> + '_ {
        (self.nodes(class).iter()).map(|node| self.graph.nodes().slot(*node))
    }

    pub fn needing(&self, need: Need) -> Vec<NodeId> {
        let partition = self.graph.nodes().partition();
        self.classes()
            .filter(|class| partition.need(*class) == Some(need))
            .collect()
    }

    pub fn include_a_variable(&self, class: NodeId) -> bool {
        self.slots(class).any(|slot| slot.owner().is_variable())
    }

    pub fn view_a_field_at(&self, node: NodeId) -> bool {
        let nodes = self.graph.nodes();
        let (slot, class) = (nodes.slot(node), nodes.partition().class(node));
        matches!(slot.owner(), SlotOwner::Field(..))
            && slot.is_whole()
            && nodes.partition().need(class) == Some(Need::View)
    }
}
