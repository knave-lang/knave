use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::text::flow_graph::FlowGraph;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::reaching_text::ReachingText;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::source::Source;
use crate::ownership::text::transfer::Transfer;

pub struct AccumulatedParameters<'g> {
    graph: &'g FlowGraph,
    moves: FxHashMap<NodeId, Vec<NodeId>>,
}

impl<'g> AccumulatedParameters<'g> {
    pub fn of(graph: &'g FlowGraph) -> Self {
        let mut moves: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for flow in graph.flows() {
            if let (Source::Slot(source), Transfer::Move) = (flow.source, flow.transfer) {
                (moves
                    .entry(graph.nodes().partition().class(source))
                    .or_default())
                .push(graph.nodes().partition().class(flow.target));
            }
        }
        Self { graph, moves }
    }

    pub fn found(&self) -> FxHashSet<BindingId> {
        let created = self.created_in_place();
        (self.graph.flows().iter())
            .filter_map(|flow| match flow.transfer {
                Transfer::Through(parameter) => Some((flow, parameter)),
                _ => None,
            })
            .filter(|(flow, _)| match flow.source {
                Source::Slot(node) => created.contains(&self.class(node)),
                Source::Text(text) => text.holds(ReachingText::OWNED),
            })
            .filter(|(flow, parameter)| self.returns_to_itself(*parameter, flow.target))
            .map(|(_, parameter)| parameter)
            .collect()
    }

    fn created_in_place(&self) -> FxHashSet<NodeId> {
        let first = (self.graph.flows().iter())
            .filter(|flow| flow.transfer == Transfer::Move)
            .filter(
                |flow| matches!(flow.source, Source::Text(text) if text.holds(ReachingText::OWNED)),
            )
            .map(|flow| self.class(flow.target));
        self.reached(first.collect(), |class| self.is_local(class))
    }

    fn returns_to_itself(&self, parameter: BindingId, call: NodeId) -> bool {
        let call = self.class(call);
        let parameter = self
            .graph
            .nodes()
            .known(&Slot::from(SlotOwner::Parameter(parameter)));
        parameter.is_some_and(|parameter| {
            let parameter = self.class(parameter);
            self.reached_from(parameter, |_| true).contains(&call)
                && (self.reached_from(call, |class| class != parameter)).contains(&call)
        })
    }

    fn reached_from(
        &self,
        source: NodeId,
        is_followed: impl Fn(NodeId) -> bool,
    ) -> FxHashSet<NodeId> {
        let next = self.moves.get(&source).cloned().unwrap_or_default();
        self.reached(next, is_followed)
    }

    fn reached(
        &self,
        mut waiting: Vec<NodeId>,
        is_followed: impl Fn(NodeId) -> bool,
    ) -> FxHashSet<NodeId> {
        let mut reached = FxHashSet::default();
        while let Some(class) = waiting.pop() {
            if is_followed(class) && reached.insert(class) {
                waiting.extend(self.moves.get(&class).into_iter().flatten());
            }
        }
        reached
    }

    fn is_local(&self, class: NodeId) -> bool {
        (self
            .graph
            .nodes()
            .partition()
            .classes()
            .get(&class)
            .into_iter()
            .flatten())
        .map(|member| self.graph.nodes().slot(*member))
        .all(|slot| matches!(slot.owner(), SlotOwner::Local(_)) && slot.is_whole())
    }

    fn class(&self, node: NodeId) -> NodeId {
        self.graph.nodes().partition().class(node)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::ownership::text::reaching_text::ReachingText;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::transfer::Transfer;

    struct RepeatedCall;

    impl RepeatedCall {
        fn fed_by(owner: SlotOwner, transfer: Transfer) -> FlowFixture {
            let through = Transfer::Through(FlowFixture::PARAMETER_BINDING);
            FlowFixture::default()
                .text(ReachingText::OWNED, (FlowFixture::OTHER_PARAMETER, 1))
                .flow((FlowFixture::OTHER_PARAMETER, owner.clone()), transfer, 2)
                .flow((owner, FlowFixture::variable()), through, 3)
                .flow(
                    (FlowFixture::PARAMETER, FlowFixture::variable()),
                    Transfer::Move,
                    4,
                )
                .flow(
                    (FlowFixture::variable(), FlowFixture::field()),
                    Transfer::Move,
                    5,
                )
                .flow(
                    (FlowFixture::field(), FlowFixture::variable()),
                    Transfer::Move,
                    6,
                )
        }

        fn fed_by_created_text(owner: SlotOwner) -> FlowFixture {
            Self::fed_by(owner.clone(), Transfer::Refer).text(ReachingText::OWNED, (owner, 7))
        }
    }

    #[test]
    fn a_parameter_that_takes_text_created_in_a_local_accumulates() {
        let call = RepeatedCall::fed_by_created_text(FlowFixture::LOCAL);
        assert!(call.accumulated().contains(&FlowFixture::PARAMETER_BINDING));
    }

    #[test]
    fn a_parameter_that_takes_text_of_another_slot_does_not_accumulate() {
        let call = RepeatedCall::fed_by_created_text(FlowFixture::field());
        assert!(call.accumulated().is_empty());
    }

    #[test]
    fn a_parameter_that_takes_text_a_local_refers_to_does_not_accumulate() {
        let call = RepeatedCall::fed_by(FlowFixture::LOCAL, Transfer::Refer);
        assert!(call.accumulated().is_empty());
    }
}
