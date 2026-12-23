use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::need::Need;
use super::node_id::NodeId;
use super::settled_classes::SettledClasses;

#[derive(Clone, Default)]
pub struct NodePartition {
    parents: Vec<NodeId>,
    needs: FxHashMap<NodeId, Need>,
    settled: OnceCell<SettledClasses>,
}

impl NodePartition {
    pub fn add(&mut self) -> NodeId {
        self.settled.take();
        let node = NodeId(self.parents.len());
        self.parents.push(node);
        node
    }

    pub fn unite(&mut self, first: NodeId, second: NodeId) {
        let (first, second) = (self.root(first), self.root(second));
        if first != second {
            self.settled.take();
            self.parents[second.0] = first;
            self.move_need(second, first);
        }
    }

    pub fn require(&mut self, node: NodeId, need: Need) {
        let class = self.root(node);
        let required = self
            .needs
            .get(&class)
            .map_or(need, |held| held.stronger(need));
        self.needs.insert(class, required);
    }

    pub fn class(&self, node: NodeId) -> NodeId {
        self.settled().class(node)
    }

    pub fn need(&self, node: NodeId) -> Option<Need> {
        self.needs.get(&self.class(node)).copied()
    }

    pub fn classes(&self) -> &FxHashMap<NodeId, Vec<NodeId>> {
        self.settled().members()
    }

    fn root(&mut self, node: NodeId) -> NodeId {
        let mut current = node;
        while self.parents[current.0] != current {
            let grandparent = self.parents[self.parents[current.0].0];
            self.parents[current.0] = grandparent;
            current = grandparent;
        }
        current
    }

    fn settled(&self) -> &SettledClasses {
        self.settled
            .get_or_init(|| SettledClasses::new(self.settled_roots()))
    }

    fn settled_roots(&self) -> Vec<NodeId> {
        let mut roots = self.parents.clone();
        for node in 0..roots.len() {
            let mut root = roots[node];
            while roots[root.0] != root {
                root = roots[root.0];
            }
            roots[node] = root;
        }
        roots
    }

    fn move_need(&mut self, from: NodeId, to: NodeId) {
        if let Some(need) = self.needs.remove(&from) {
            self.require(to, need);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Need, NodePartition};

    #[test]
    fn a_need_follows_its_node_into_a_united_class() {
        let mut partition = NodePartition::default();
        let (first, second) = (partition.add(), partition.add());
        partition.require(second, Need::View);
        partition.unite(first, second);
        assert_eq!(partition.need(first), Some(Need::View));
    }

    #[test]
    fn uniting_two_needs_keeps_the_stronger() {
        let mut partition = NodePartition::default();
        let (first, second) = (partition.add(), partition.add());
        partition.require(first, Need::OwnedOrMixed);
        partition.require(second, Need::Owned);
        partition.unite(first, second);
        assert_eq!(partition.need(second), Some(Need::Owned));
    }

    #[test]
    fn a_union_after_a_read_moves_the_node_into_the_class() {
        let mut partition = NodePartition::default();
        let (first, second) = (partition.add(), partition.add());
        assert_ne!(partition.class(first), partition.class(second));
        partition.unite(first, second);
        assert_eq!(partition.class(first), partition.class(second));
        let third = partition.add();
        assert_eq!(partition.classes()[&partition.class(third)], vec![third]);
    }

    #[test]
    fn a_long_chain_of_unions_settles_into_one_class() {
        let mut partition = NodePartition::default();
        let nodes: Vec<_> = (0..64).map(|_| partition.add()).collect();
        for pair in nodes.windows(2) {
            partition.unite(pair[1], pair[0]);
        }
        let class = partition.class(nodes[0]);
        assert!(nodes.iter().all(|node| partition.class(*node) == class));
        assert_eq!(partition.classes()[&class].len(), nodes.len());
    }
}
