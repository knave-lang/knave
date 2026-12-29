use rustc_hash::{FxHashMap, FxHashSet};

use super::flow_graph::FlowGraph;
use super::need::Need;
use super::node_id::NodeId;
use super::source::Source;
use super::transfer::Transfer;
use crate::core::BindingId;

pub struct StoredParameters<'g> {
    graph: &'g FlowGraph,
    classes: &'g FxHashMap<NodeId, Vec<NodeId>>,
    movers: FxHashMap<NodeId, Vec<NodeId>>,
}

impl<'g> StoredParameters<'g> {
    pub fn new(graph: &'g FlowGraph, classes: &'g FxHashMap<NodeId, Vec<NodeId>>) -> Self {
        let mut movers: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for flow in graph.flows() {
            if let (Source::Slot(source), Transfer::Move) = (flow.source, flow.transfer) {
                movers
                    .entry(graph.partition().class(flow.target))
                    .or_default()
                    .push(graph.partition().class(source));
            }
        }
        Self {
            graph,
            classes,
            movers,
        }
    }

    pub fn find(&self) -> FxHashSet<BindingId> {
        let storing = self.classes_reaching_storage();
        self.parameters()
            .filter(|(_, class)| storing.contains(class) && !self.keeps_its_pin(*class))
            .map(|(binding, _)| binding)
            .collect()
    }

    fn parameters(&self) -> impl Iterator<Item = (BindingId, NodeId)> + '_ {
        self.classes.iter().flat_map(|(class, members)| {
            members
                .iter()
                .filter_map(|member| self.graph.slot(*member).parameter())
                .map(|binding| (binding, *class))
        })
    }

    fn classes_reaching_storage(&self) -> FxHashSet<NodeId> {
        let mut reaching = FxHashSet::default();
        let mut pending: Vec<NodeId> = (self.classes.keys().copied())
            .filter(|class| self.stores(*class))
            .collect();
        while let Some(class) = pending.pop() {
            if reaching.insert(class) {
                pending.extend(self.movers.get(&class).into_iter().flatten());
            }
        }
        reaching
    }

    fn stores(&self, class: NodeId) -> bool {
        match self.graph.partition().need(class) {
            _ if self.keeps_its_pin(class) => false,
            Some(Need::Owned) => true,
            _ => self.holds_stored_place(class),
        }
    }

    fn keeps_its_pin(&self, class: NodeId) -> bool {
        matches!(
            self.graph.partition().need(class),
            Some(Need::View | Need::Lent)
        )
    }

    fn holds_stored_place(&self, class: NodeId) -> bool {
        (self.classes[&class].iter()).any(|member| self.graph.slot(*member).is_stored_place())
    }
}
