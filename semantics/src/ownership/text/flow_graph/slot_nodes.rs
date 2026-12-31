use std::collections::hash_map::Entry;

use rustc_hash::FxHashMap;

use crate::ownership::text::need::Need;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::node_partition::NodePartition;
use crate::ownership::text::slot::Slot;

#[derive(Clone, Default)]
pub struct SlotNodes {
    slots: Vec<Slot>,
    ids: FxHashMap<Slot, NodeId>,
    partition: NodePartition,
}

impl SlotNodes {
    pub fn node(&mut self, slot: Slot) -> NodeId {
        match self.ids.entry(slot) {
            Entry::Occupied(known) => *known.get(),
            Entry::Vacant(unknown) => {
                let id = self.partition.add();
                self.slots.push(unknown.key().clone());
                *unknown.insert(id)
            }
        }
    }

    pub fn known(&self, slot: &Slot) -> Option<NodeId> {
        self.ids.get(slot).copied()
    }

    pub fn slot(&self, node: NodeId) -> &Slot {
        &self.slots[node.0]
    }

    pub fn unite(&mut self, first: NodeId, second: NodeId) {
        self.partition.unite(first, second);
    }

    pub fn require(&mut self, node: NodeId, need: Need) {
        self.partition.require(node, need);
    }

    pub fn pin(&mut self, slot: Slot, need: Need) {
        let node = self.node(slot);
        self.require(node, need);
    }

    pub fn partition(&self) -> &NodePartition {
        &self.partition
    }
}

#[cfg(test)]
mod tests {
    use super::{Slot, SlotNodes};
    use crate::core::BindingId;
    use crate::ownership::text::slot_owner::SlotOwner;

    struct Locals;

    impl Locals {
        fn slot(index: u32) -> Slot {
            Slot::from(SlotOwner::Local(BindingId::from_index(index)))
        }
    }

    #[test]
    fn a_slot_asked_for_twice_is_one_node() {
        let mut nodes = SlotNodes::default();
        assert_eq!(nodes.node(Locals::slot(1)), nodes.node(Locals::slot(1)));
    }

    #[test]
    fn united_nodes_share_one_class() {
        let mut nodes = SlotNodes::default();
        let first = nodes.node(Locals::slot(1));
        let second = nodes.node(Locals::slot(2));
        nodes.unite(first, second);
        nodes.unite(second, first);
        let partition = nodes.partition();
        assert_eq!(partition.class(first), partition.class(second));
        assert_eq!(partition.classes()[&partition.class(first)].len(), 2);
    }
}
