use rustc_hash::{FxHashMap, FxHashSet};

use super::class_role::ClassRole;
use super::flow::Flow;
use super::flow_graph::FlowGraph;
use super::need::Need;
use super::node_id::NodeId;
use super::parameter_rule::ParameterRule;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::stored_parameters::StoredParameters;
use crate::core::BindingId;

pub struct SlotClasses<'g> {
    graph: &'g FlowGraph,
    members: &'g FxHashMap<NodeId, Vec<NodeId>>,
    stored: FxHashSet<BindingId>,
    rule: ParameterRule,
    variables: FxHashSet<NodeId>,
    flows: Vec<&'g Flow>,
}

impl<'g> SlotClasses<'g> {
    pub fn whole_program(graph: &'g FlowGraph) -> Self {
        Self::new(graph, ParameterRule::WholeProgram)
    }

    pub fn per_function(graph: &'g FlowGraph, settled: FxHashSet<BindingId>) -> Self {
        Self::new(graph, ParameterRule::PerFunction { settled })
    }

    fn new(graph: &'g FlowGraph, rule: ParameterRule) -> Self {
        let members = graph.partition().classes();
        let flows = graph.flows().iter().collect();
        Self {
            graph,
            members,
            stored: StoredParameters::new(graph, members).find(),
            rule,
            variables: Self::variable_classes(graph, members),
            flows,
        }
    }

    pub fn roles(&self) -> Vec<(NodeId, ClassRole)> {
        let tied = self.tied_variables();
        (self.members.keys())
            .map(|class| (*class, self.role(*class, tied.get(class).copied())))
            .collect()
    }

    pub fn flows(&self) -> &[&'g Flow] {
        &self.flows
    }

    pub fn class(&self, node: NodeId) -> NodeId {
        self.graph.partition().class(node)
    }

    pub fn need(&self, class: NodeId) -> Option<Need> {
        self.graph.partition().need(class)
    }

    pub fn is_variable(&self, class: NodeId) -> bool {
        self.variables.contains(&class)
    }

    pub fn ties_only_moved_text(&self) -> bool {
        self.rule.is_per_function()
    }

    pub fn variables_onward(&self, variable: NodeId) -> FxHashSet<NodeId> {
        let mut reached = FxHashSet::from_iter([variable]);
        let mut waiting = vec![variable];
        while let Some(class) = waiting.pop() {
            for flow in &self.flows {
                if let Source::Slot(source) = flow.source
                    && self.class(source) == class
                    && reached.insert(self.class(flow.target))
                {
                    waiting.push(self.class(flow.target));
                }
            }
        }
        reached.retain(|class| self.is_variable(*class));
        reached
    }

    pub fn is_read_only_parameter(&self, node: NodeId) -> bool {
        self.graph
            .slot(node)
            .parameter()
            .is_some_and(|binding| !self.stored.contains(&binding) && !self.rule.settles(binding))
    }

    fn variable_classes(
        graph: &FlowGraph,
        members: &FxHashMap<NodeId, Vec<NodeId>>,
    ) -> FxHashSet<NodeId> {
        members
            .iter()
            .filter(|(_, members)| {
                members
                    .iter()
                    .any(|member| graph.slot(*member).owner().is_variable())
            })
            .map(|(class, _)| *class)
            .collect()
    }

    fn tied_variables(&self) -> FxHashMap<NodeId, NodeId> {
        self.flows()
            .iter()
            .filter_map(|flow| match flow.source {
                Source::Slot(node) if self.is_read_only_parameter(node) => {
                    Some((self.class(node), self.class(flow.target)))
                }
                _ => None,
            })
            .filter(|(_, target)| self.is_variable(*target))
            .collect()
    }

    fn role(&self, class: NodeId, tied: Option<NodeId>) -> ClassRole {
        let members: Vec<&Slot> = self.slots(class).collect();
        match self.pinned_need(class, &members) {
            Some(Need::Owned) => ClassRole::NeedsOwned,
            Some(Need::View) => ClassRole::KeepsView,
            Some(Need::Lent) => ClassRole::KeepsLent,
            Some(Need::Lendable) => Self::lendable_role(&members),
            _ if members.iter().any(|slot| self.is_stored(slot)) => ClassRole::Stored,
            _ if members.iter().any(|slot| slot.parameter().is_some()) => {
                ClassRole::Parameter { tied }
            }
            _ => Self::unpinned_role(&members),
        }
    }

    fn pinned_need(&self, class: NodeId, members: &[&Slot]) -> Option<Need> {
        let need = self.need(class);
        let viewed_parameter =
            need == Some(Need::View) && members.iter().any(|slot| slot.parameter().is_some());
        if viewed_parameter && self.rule.is_per_function() {
            None
        } else {
            need
        }
    }

    fn lendable_role(members: &[&Slot]) -> ClassRole {
        if members.iter().any(|slot| slot.parameter().is_some()) {
            ClassRole::KeepsLent
        } else {
            ClassRole::Lendable
        }
    }

    fn unpinned_role(members: &[&Slot]) -> ClassRole {
        if members.iter().all(|slot| slot.is_local()) {
            ClassRole::Local
        } else if Self::holds_only_parameter_elements(members) {
            ClassRole::ParameterElement
        } else if members.iter().any(|slot| slot.owner().is_decided()) {
            ClassRole::Held
        } else {
            ClassRole::Passing
        }
    }

    fn holds_only_parameter_elements(members: &[&Slot]) -> bool {
        let decided: Vec<&&Slot> = members
            .iter()
            .filter(|slot| slot.owner().is_decided())
            .collect();
        !decided.is_empty()
            && decided.iter().all(|slot| {
                matches!(slot.owner(), SlotOwner::Parameter(_)) && slot.parameter().is_none()
            })
    }

    fn is_stored(&self, slot: &Slot) -> bool {
        slot.is_stored_place()
            || slot
                .parameter()
                .is_some_and(|binding| self.stored.contains(&binding))
    }

    fn slots(&self, class: NodeId) -> impl Iterator<Item = &'g Slot> + '_ {
        self.members
            .get(&class)
            .into_iter()
            .flatten()
            .map(|member| self.graph.slot(*member))
    }
}
