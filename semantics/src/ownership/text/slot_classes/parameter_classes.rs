use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::text::class_role::ClassRole;
use crate::ownership::text::flow_graph::FlowGraph;
use crate::ownership::text::need::Need;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::parameter_rule::ParameterRule;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::source::Source;
use crate::ownership::text::stored_parameters::StoredParameters;
use crate::ownership::text::transfer::Transfer;

pub struct ParameterClasses<'g> {
    graph: &'g FlowGraph,
    rule: ParameterRule,
    stored: FxHashSet<BindingId>,
    kept_in_elements: FxHashSet<BindingId>,
    moved_beside_lent: FxHashSet<BindingId>,
    handed_to_lent: FxHashSet<NodeId>,
}

impl<'g> ParameterClasses<'g> {
    pub fn new(graph: &'g FlowGraph, rule: ParameterRule) -> Self {
        let parameters = StoredParameters::new(graph, graph.nodes().partition().classes());
        Self {
            graph,
            rule,
            stored: parameters.find(),
            kept_in_elements: parameters.kept_in_elements(),
            moved_beside_lent: parameters.moved_beside_lent_text(),
            handed_to_lent: Self::handed_to_lent(graph),
        }
    }

    pub fn is_read_only(&self, node: NodeId) -> bool {
        (self.graph.nodes().slot(node).parameter()).is_some_and(|binding| {
            !self.stored.contains(&binding)
                && !self.is_kept_in_an_element(binding)
                && !self.rule.settles(binding)
        })
    }

    pub fn is_lent(&self, node: NodeId) -> bool {
        let class = self.graph.nodes().partition().class(node);
        let parameter = self.graph.nodes().slot(node).parameter();
        self.is_read_only(node)
            && (self.handed_to_lent.contains(&class)
                || parameter.is_some_and(|binding| self.rule.lends(binding)))
    }

    pub fn follow_their_flows(&self) -> bool {
        self.rule.is_per_function()
    }

    pub fn role(&self, class: NodeId, members: &[&Slot]) -> Option<ClassRole> {
        let any = |holds: &dyn Fn(BindingId) -> bool| {
            (members.iter())
                .filter_map(|slot| slot.parameter())
                .any(holds)
        };
        if any(&|binding| self.stored.contains(&binding)) {
            Some(ClassRole::Stored)
        } else if self.handed_to_lent.contains(&class) || any(&|binding| self.rule.lends(binding)) {
            Some(ClassRole::KeepsLent)
        } else if any(&|binding| self.rule.views(binding)) {
            Some(ClassRole::KeepsView)
        } else if any(&|binding| self.is_kept_in_an_element(binding)) {
            Some(ClassRole::Held)
        } else {
            None
        }
    }

    pub fn tied_role(&self, members: &[&Slot], tied: Option<NodeId>) -> ClassRole {
        let moved_beside_lent = (members.iter())
            .filter_map(|slot| slot.parameter())
            .any(|binding| self.moved_beside_lent.contains(&binding));
        match tied {
            _ if self.follow_their_flows() => ClassRole::ViewCandidate { tied },
            Some(variable) if moved_beside_lent => ClassRole::Moved { variable },
            _ => ClassRole::Parameter { tied },
        }
    }

    fn is_kept_in_an_element(&self, parameter: BindingId) -> bool {
        self.kept_in_elements.contains(&parameter) && !self.rule.hands_a_reference(parameter)
    }

    fn handed_to_lent(graph: &FlowGraph) -> FxHashSet<NodeId> {
        let nodes = graph.nodes();
        let partition = nodes.partition();
        (graph.flows().iter())
            .filter(|flow| partition.need(flow.target) == Some(Need::Lent))
            .filter_map(|flow| match (flow.source, flow.transfer) {
                (Source::Slot(node), Transfer::Move) if !nodes.slot(node).is_stored_place() => {
                    Some(partition.class(node))
                }
                _ => None,
            })
            .collect()
    }
}
