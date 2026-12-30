pub mod class_members;
pub mod class_roles;
pub mod parameter_classes;

use rustc_hash::FxHashSet;

use super::flow_graph::FlowGraph;
use super::need::Need;
use super::node_id::NodeId;
use super::parameter_rule::ParameterRule;
use super::slot_classes::class_members::ClassMembers;
use super::slot_classes::parameter_classes::ParameterClasses;

pub struct SlotClasses<'g> {
    graph: &'g FlowGraph,
    members: ClassMembers<'g>,
    parameters: ParameterClasses<'g>,
    variables: FxHashSet<NodeId>,
}

impl<'g> SlotClasses<'g> {
    pub fn new(graph: &'g FlowGraph, rule: ParameterRule) -> Self {
        let members = ClassMembers::of(graph);
        let variables = (members.classes())
            .filter(|class| members.include_a_variable(*class))
            .collect();
        Self {
            graph,
            members,
            parameters: ParameterClasses::new(graph, rule),
            variables,
        }
    }

    pub fn graph(&self) -> &'g FlowGraph {
        self.graph
    }

    pub fn members(&self) -> &ClassMembers<'g> {
        &self.members
    }

    pub fn parameters(&self) -> &ParameterClasses<'g> {
        &self.parameters
    }

    pub fn class(&self, node: NodeId) -> NodeId {
        self.graph.nodes().partition().class(node)
    }

    pub fn need(&self, class: NodeId) -> Option<Need> {
        self.graph.nodes().partition().need(class)
    }

    pub fn is_variable(&self, class: NodeId) -> bool {
        self.variables.contains(&class)
    }
}
