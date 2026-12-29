use rustc_hash::FxHashMap;

use super::node_id::NodeId;

#[derive(Clone)]
pub struct SettledClasses {
    roots: Vec<NodeId>,
    members: FxHashMap<NodeId, Vec<NodeId>>,
}

impl SettledClasses {
    pub fn new(roots: Vec<NodeId>) -> Self {
        let mut members: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for (node, root) in roots.iter().enumerate() {
            members.entry(*root).or_default().push(NodeId(node));
        }
        Self { roots, members }
    }

    pub fn class(&self, node: NodeId) -> NodeId {
        self.roots[node.0]
    }

    pub fn members(&self) -> &FxHashMap<NodeId, Vec<NodeId>> {
        &self.members
    }
}
