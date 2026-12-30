use rustc_hash::{FxHashMap, FxHashSet};

use super::flow_graph::FlowGraph;
use super::need::Need;
use super::node_id::NodeId;
use super::slot::slot_depth::SlotDepth;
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
                    .entry(graph.nodes().partition().class(flow.target))
                    .or_default()
                    .push(graph.nodes().partition().class(source));
            }
        }
        Self {
            graph,
            classes,
            movers,
        }
    }

    pub fn find(&self) -> FxHashSet<BindingId> {
        self.reaching(|class| self.stores(class))
    }

    pub fn kept_in_elements(&self) -> FxHashSet<BindingId> {
        self.reaching(|class| self.holds_an_element(class))
    }

    pub fn moved_beside_lent_text(&self) -> FxHashSet<BindingId> {
        self.parameters()
            .filter(|(_, class)| self.meets_lent_text(*class))
            .map(|(binding, _)| binding)
            .collect()
    }

    fn meets_lent_text(&self, parameter: NodeId) -> bool {
        (self.movers.iter())
            .filter(|(target, movers)| movers.contains(&parameter) && self.is_variable(**target))
            .any(|(target, _)| self.takes_lent_text_beside(*target, parameter))
    }

    fn takes_lent_text_beside(&self, variable: NodeId, parameter: NodeId) -> bool {
        let partition = self.graph.nodes().partition();
        (self.graph.flows().iter())
            .filter(|flow| {
                partition.class(flow.target) == variable && flow.transfer == Transfer::Lend
            })
            .any(|flow| {
                !matches!(flow.source, Source::Slot(node) if partition.class(node) == parameter)
            })
    }

    fn is_variable(&self, class: NodeId) -> bool {
        (self.classes[&class].iter())
            .any(|member| self.graph.nodes().slot(*member).owner().is_variable())
    }

    fn reaching(&self, stores: impl Fn(NodeId) -> bool) -> FxHashSet<BindingId> {
        let storing = self.classes_moving_into(stores);
        self.parameters()
            .filter(|(_, class)| storing.contains(class) && !self.keeps_its_pin(*class))
            .map(|(binding, _)| binding)
            .collect()
    }

    fn parameters(&self) -> impl Iterator<Item = (BindingId, NodeId)> + '_ {
        self.classes.iter().flat_map(|(class, members)| {
            members
                .iter()
                .filter_map(|member| self.graph.nodes().slot(*member).parameter())
                .map(|binding| (binding, *class))
        })
    }

    fn classes_moving_into(&self, stores: impl Fn(NodeId) -> bool) -> FxHashSet<NodeId> {
        let mut reaching = FxHashSet::default();
        let mut pending: Vec<NodeId> = (self.classes.keys().copied())
            .filter(|class| stores(*class))
            .collect();
        while let Some(class) = pending.pop() {
            if reaching.insert(class) {
                pending.extend(self.movers.get(&class).into_iter().flatten());
            }
        }
        reaching
    }

    fn stores(&self, class: NodeId) -> bool {
        match self.graph.nodes().partition().need(class) {
            _ if self.keeps_its_pin(class) => false,
            Some(Need::Owned) => true,
            Some(Need::Given) => false,
            _ => self.holds_stored_place(class),
        }
    }

    fn holds_an_element(&self, class: NodeId) -> bool {
        (self.classes[&class].iter())
            .any(|member| SlotDepth::of(self.graph.nodes().slot(*member)).is_inside_a_value())
    }

    fn keeps_its_pin(&self, class: NodeId) -> bool {
        matches!(
            self.graph.nodes().partition().need(class),
            Some(Need::View | Need::Lent)
        )
    }

    fn holds_stored_place(&self, class: NodeId) -> bool {
        (self.classes[&class].iter())
            .any(|member| self.graph.nodes().slot(*member).is_stored_place())
    }
}
