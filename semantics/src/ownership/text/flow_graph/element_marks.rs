use rustc_hash::FxHashSet;

use crate::ownership::text::node_id::NodeId;

#[derive(Clone, Default)]
pub struct ElementMarks {
    viewing: FxHashSet<NodeId>,
    referred: FxHashSet<NodeId>,
}

impl ElementMarks {
    pub fn view_only(&mut self, variable: NodeId) {
        self.viewing.insert(variable);
    }

    pub fn refer_to(&mut self, element: NodeId) {
        self.referred.insert(element);
    }

    pub fn are_only_viewed_at(&self, node: NodeId) -> bool {
        self.viewing.contains(&node)
    }

    pub fn are_referred_to_at(&self, node: NodeId) -> bool {
        self.referred.contains(&node)
    }
}
