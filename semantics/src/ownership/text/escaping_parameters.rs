use rustc_hash::{FxHashMap, FxHashSet};

use super::flow_graph::FlowGraph;
use super::node_id::NodeId;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::wrapped_text_slots::WrappedTextSlots;
use crate::core::BindingId;

pub struct EscapingParameters<'g> {
    graph: &'g FlowGraph,
    viewed: &'g FxHashSet<BindingId>,
    wrapped: &'g WrappedTextSlots,
    members: &'g FxHashMap<NodeId, Vec<NodeId>>,
    targets: FxHashMap<NodeId, Vec<NodeId>>,
}

impl<'g> EscapingParameters<'g> {
    pub fn new(
        graph: &'g FlowGraph,
        viewed: &'g FxHashSet<BindingId>,
        wrapped: &'g WrappedTextSlots,
    ) -> Self {
        let mut targets: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for flow in graph.flows() {
            if let Source::Slot(node) = flow.source {
                let partition = graph.nodes().partition();
                (targets.entry(partition.class(node)).or_default())
                    .push(partition.class(flow.target));
            }
        }
        Self {
            graph,
            viewed,
            wrapped,
            members: graph.nodes().partition().classes(),
            targets,
        }
    }

    pub fn found(&self, among: &FxHashSet<BindingId>) -> FxHashSet<BindingId> {
        (self.members.keys())
            .filter(|class| {
                self.parameters(**class)
                    .any(|binding| among.contains(&binding))
            })
            .filter(|class| self.escapes(**class))
            .flat_map(|class| self.parameters(*class))
            .collect()
    }

    fn escapes(&self, class: NodeId) -> bool {
        self.shares_a_slot(class)
            || self
                .reached(class)
                .any(|reached| self.holds_a_place(reached))
    }

    fn reached(&self, class: NodeId) -> impl Iterator<Item = NodeId> {
        let mut seen = FxHashSet::default();
        let mut waiting = vec![class];
        while let Some(next) = waiting.pop() {
            let onward = self.targets.get(&next).into_iter().flatten();
            waiting.extend(onward.filter(|target| seen.insert(**target)));
        }
        seen.into_iter()
    }

    fn shares_a_slot(&self, class: NodeId) -> bool {
        self.members[&class].iter().any(|member| {
            let slot = self.graph.nodes().slot(*member);
            slot.parameter().is_none() && !self.wrapped.wraps(slot)
        })
    }

    fn holds_a_place(&self, class: NodeId) -> bool {
        self.members[&class].iter().any(|member| {
            let slot = self.graph.nodes().slot(*member);
            !self.wrapped.wraps(slot)
                && !(slot.parameter()).is_some_and(|taker| self.viewed.contains(&taker))
                && !matches!(
                    slot.owner(),
                    SlotOwner::Variable(..)
                        | SlotOwner::Query(_)
                        | SlotOwner::Argument(_)
                        | SlotOwner::CallResult(_)
                        | SlotOwner::Written(_)
                        | SlotOwner::Branches(_)
                )
        })
    }

    fn parameters(&self, class: NodeId) -> impl Iterator<Item = BindingId> + '_ {
        self.members[&class]
            .iter()
            .filter_map(|member| self.graph.nodes().slot(*member).parameter())
    }
}
