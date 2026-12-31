use rustc_hash::{FxHashMap, FxHashSet};

use super::flow_graph::FlowGraph;
use super::node_id::NodeId;
use super::slot_classes::SlotClasses;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::transfer::Transfer;
use crate::core::BindingId;

#[derive(Default)]
pub struct CallResults {
    results: FxHashMap<NodeId, NodeId>,
    reaching: FxHashMap<NodeId, FxHashSet<BindingId>>,
}

impl CallResults {
    pub fn of(graph: &FlowGraph, classes: &SlotClasses<'_>) -> Self {
        let mut results = FxHashMap::default();
        for flow in graph.flows() {
            let Source::Slot(source) = flow.source else {
                continue;
            };
            let per_call = matches!(
                graph.nodes().slot(flow.target).owner(),
                SlotOwner::CallResult(_)
            );
            if per_call && matches!(graph.nodes().slot(source).owner(), SlotOwner::Result(_)) {
                results.insert(classes.class(flow.target), classes.class(source));
            }
        }
        let feeds = ResultFeeds::of(graph, classes);
        let reaching = results
            .values()
            .map(|result| (*result, feeds.parameters_reaching(*result)))
            .collect();
        Self { results, reaching }
    }

    pub fn result_of(&self, per_call: NodeId) -> Option<NodeId> {
        self.results.get(&per_call).copied()
    }

    pub fn reaches(&self, result: NodeId, parameter: BindingId) -> bool {
        self.reaching
            .get(&result)
            .is_some_and(|parameters| parameters.contains(&parameter))
    }
}

struct ResultFeeds<'f, 'g> {
    graph: &'f FlowGraph,
    classes: &'f SlotClasses<'g>,
    sources: FxHashMap<NodeId, Vec<NodeId>>,
}

impl<'f, 'g> ResultFeeds<'f, 'g> {
    fn of(graph: &'f FlowGraph, classes: &'f SlotClasses<'g>) -> Self {
        let mut sources: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for flow in graph.flows() {
            if let (Source::Slot(source), Transfer::Move | Transfer::Refer | Transfer::Reborrow) =
                (flow.source, flow.transfer)
            {
                (sources.entry(classes.class(flow.target)).or_default())
                    .push(classes.class(source));
            }
        }
        Self {
            graph,
            classes,
            sources,
        }
    }

    fn parameters_reaching(&self, result: NodeId) -> FxHashSet<BindingId> {
        let classes = self.graph.nodes().partition().classes();
        self.feeding_classes(result)
            .into_iter()
            .flat_map(|class| classes[&class].iter().copied())
            .filter(|node| self.classes.parameters().is_read_only(*node))
            .filter_map(|node| self.graph.nodes().slot(node).parameter())
            .collect()
    }

    fn feeding_classes(&self, result: NodeId) -> FxHashSet<NodeId> {
        let mut seen = FxHashSet::default();
        let mut pending = vec![result];
        while let Some(class) = pending.pop() {
            if seen.insert(class) {
                pending.extend(self.sources.get(&class).into_iter().flatten());
            }
        }
        seen
    }
}
