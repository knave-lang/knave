use rustc_hash::{FxHashMap, FxHashSet};

use super::flow_graph::FlowGraph;
use super::node_id::NodeId;
use super::source::Source;
use crate::core::BindingId;

pub struct ReachedClasses<'g> {
    graph: &'g FlowGraph,
    successors: FxHashMap<NodeId, Vec<NodeId>>,
    predecessors: FxHashMap<NodeId, Vec<NodeId>>,
}

impl<'g> ReachedClasses<'g> {
    pub fn new(graph: &'g FlowGraph) -> Self {
        let partition = graph.partition();
        let mut successors: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        let mut predecessors: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for flow in graph.flows() {
            if let Source::Slot(source) = flow.source {
                let (source, target) = (partition.class(source), partition.class(flow.target));
                successors.entry(source).or_default().push(target);
                predecessors.entry(target).or_default().push(source);
            }
        }
        Self {
            graph,
            successors,
            predecessors,
        }
    }

    pub fn deciding(&self, parameters: &FxHashSet<BindingId>) -> FxHashSet<NodeId> {
        let reached = self.reached_from(self.classes_holding(parameters));
        self.with_what_decides(reached)
    }

    fn classes_holding(&self, parameters: &FxHashSet<BindingId>) -> Vec<NodeId> {
        (self.graph.partition().classes().iter())
            .filter(|(_, members)| {
                members.iter().any(|member| {
                    (self.graph.slot(*member).parameter())
                        .is_some_and(|binding| parameters.contains(&binding))
                })
            })
            .map(|(class, _)| *class)
            .collect()
    }

    fn reached_from(&self, starts: Vec<NodeId>) -> FxHashSet<NodeId> {
        let mut reached = FxHashSet::default();
        let mut pending = starts;
        while let Some(class) = pending.pop() {
            if reached.insert(class) {
                pending.extend(self.successors.get(&class).into_iter().flatten());
            }
        }
        reached
    }

    fn with_what_decides(&self, reached: FxHashSet<NodeId>) -> FxHashSet<NodeId> {
        let mut deciding = FxHashSet::default();
        let mut pending: Vec<NodeId> = reached.into_iter().collect();
        while let Some(class) = pending.pop() {
            if deciding.insert(class) {
                pending.extend(self.predecessors.get(&class).into_iter().flatten());
                pending.extend(self.variables_a_parameter_class_feeds(class));
            }
        }
        deciding
    }

    fn variables_a_parameter_class_feeds(&self, class: NodeId) -> Vec<NodeId> {
        if !self.holds(class, |member| {
            self.graph.slot(member).parameter().is_some()
        }) {
            return Vec::new();
        }
        (self.successors.get(&class).into_iter().flatten().copied())
            .filter(|target| {
                self.holds(*target, |member| {
                    self.graph.slot(member).owner().is_variable()
                })
            })
            .collect()
    }

    fn holds(&self, class: NodeId, wanted: impl Fn(NodeId) -> bool) -> bool {
        self.graph.partition().classes()[&class]
            .iter()
            .any(|member| wanted(*member))
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::ownership::text::reaching_text::ReachingText;
    use crate::ownership::text::transfer::Transfer;

    #[test]
    fn a_class_the_parameter_reaches_decides_it() {
        let mut flows = FlowFixture::default().flow(
            (FlowFixture::PARAMETER, FlowFixture::LOCAL),
            Transfer::Move,
            1,
        );
        assert!(flows.decides_the_parameter(&FlowFixture::LOCAL));
    }

    #[test]
    fn a_class_feeding_a_reached_class_decides_it() {
        let mut flows = FlowFixture::default()
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            )
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::LOCAL),
                Transfer::Move,
                2,
            );
        assert!(flows.decides_the_parameter(&FlowFixture::OTHER_LOCAL));
    }

    #[test]
    fn a_variable_tied_to_a_feeding_parameter_decides_it_with_its_feeds() {
        let mut flows = FlowFixture::default()
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            )
            .flow(
                (FlowFixture::OTHER_PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                2,
            )
            .flow(
                (FlowFixture::OTHER_PARAMETER, FlowFixture::variable()),
                Transfer::Refer,
                3,
            )
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::variable()),
                Transfer::Move,
                4,
            );
        assert!(flows.decides_the_parameter(&FlowFixture::variable()));
        assert!(flows.decides_the_parameter(&FlowFixture::OTHER_LOCAL));
    }

    #[test]
    fn a_class_that_neither_reaches_nor_feeds_the_parameter_is_left_out() {
        let mut flows = FlowFixture::default()
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            )
            .text(ReachingText::OWNED, (FlowFixture::OTHER_LOCAL, 2))
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::field()),
                Transfer::Move,
                3,
            );
        assert!(!flows.decides_the_parameter(&FlowFixture::OTHER_LOCAL));
    }

    #[test]
    fn a_feeding_parameter_brings_in_only_the_variables_it_reaches() {
        let mut flows = FlowFixture::default()
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            )
            .flow(
                (FlowFixture::OTHER_PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                2,
            )
            .flow(
                (FlowFixture::OTHER_PARAMETER, FlowFixture::field()),
                Transfer::Move,
                3,
            );
        assert!(!flows.decides_the_parameter(&FlowFixture::field()));
    }

    #[test]
    fn a_feeding_class_with_no_parameter_brings_in_no_variable() {
        let mut flows = FlowFixture::default()
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            )
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::LOCAL),
                Transfer::Move,
                2,
            )
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::variable()),
                Transfer::Move,
                3,
            );
        assert!(!flows.decides_the_parameter(&FlowFixture::variable()));
    }
}
