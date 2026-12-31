use rustc_hash::FxHashSet;

use super::call_results::CallResults;
use super::flow_graph::FlowGraph;
use super::flow_origin::FlowOrigin;
use super::need::Need;
use super::node_id::NodeId;
use super::parameter_rule::ParameterRule;
use super::parameters::accumulated_parameters::AccumulatedParameters;
use super::reaching_text::ReachingText;
use super::refusal::RefusalCause;
use super::refusal_sites::RefusalSites;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_classes::SlotClasses;
use super::slot_listing::SlotListing;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_decision_table::TextDecisionTable;
use super::text_facts::TextFacts;
use super::text_program::site::Site;
use super::text_refusals::TextRefusals;
use super::text_value::TextValue;
use super::transfer::Transfer;
use super::viewed_parameters::ViewedParameters;
use super::wrapped_text_slots::WrappedTextSlots;
use crate::core::BindingId;
use crate::source::{SourceId, Span};
use crate::types::GenericId;

pub struct FlowFixture {
    graph: FlowGraph,
    origin: FlowOrigin,
}

impl Default for FlowFixture {
    fn default() -> Self {
        Self {
            graph: FlowGraph::default(),
            origin: FlowOrigin::Written,
        }
    }
}

impl FlowFixture {
    pub const PARAMETER_BINDING: BindingId = BindingId::from_index(1);
    pub const PARAMETER: SlotOwner = SlotOwner::Parameter(Self::PARAMETER_BINDING);
    pub const OTHER_PARAMETER: SlotOwner = SlotOwner::Parameter(BindingId::from_index(2));
    pub const LOCAL: SlotOwner = SlotOwner::Local(BindingId::from_index(3));
    pub const OTHER_LOCAL: SlotOwner = SlotOwner::Local(BindingId::from_index(4));

    pub fn span(at: usize) -> Span {
        Span::new(SourceId::new(0), at..at + 1)
    }

    pub fn site(at: usize) -> Site {
        Site::from(Self::span(at))
    }

    pub fn field() -> SlotOwner {
        SlotOwner::Field(BindingId::from_index(5), "name".into())
    }

    pub fn variable() -> SlotOwner {
        SlotOwner::Variable(Self::site(90), GenericId::new(0))
    }

    pub fn text(mut self, kind: ReachingText, (into, at): (SlotOwner, usize)) -> Self {
        let value = TextValue::from(Source::Text(kind), Self::span(at));
        self.graph.receive(&Slot::from(into), &value, self.origin);
        self
    }

    pub fn flow(
        mut self,
        (from, into): (SlotOwner, SlotOwner),
        transfer: Transfer,
        at: usize,
    ) -> Self {
        let source = self.node(&from);
        let value = TextValue::from(Source::Slot(source), Self::span(at)).transferred(transfer);
        self.graph.receive(&Slot::from(into), &value, self.origin);
        self
    }

    pub fn united(mut self, first: SlotOwner, second: SlotOwner) -> Self {
        let (first, second) = (self.node(&first), self.node(&second));
        self.graph.nodes_mut().unite(first, second);
        self
    }

    pub fn required(mut self, owner: SlotOwner, need: Need) -> Self {
        self.graph.nodes_mut().pin(Slot::from(owner), need);
        self
    }

    pub fn representation(&self, owner: SlotOwner) -> Representation {
        let classes = SlotClasses::new(&self.graph, ParameterRule::WholeProgram);
        let calls = CallResults::of(&self.graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        TextDecisionTable::decide(&self.graph, &classes, (&facts, &SlotListing::default()))
            .of_slot(&Slot::from(owner))
    }

    pub fn viewed(&self) -> FxHashSet<BindingId> {
        self.viewed_beside(&FxHashSet::default())
    }

    pub fn viewed_beside(&self, viewed: &FxHashSet<BindingId>) -> FxHashSet<BindingId> {
        let lent = [Self::PARAMETER_BINDING].into_iter().collect();
        let wrapped = WrappedTextSlots::default();
        ViewedParameters::new(&self.graph, (&lent, viewed), &wrapped).decided()
    }

    pub fn accumulated(&self) -> FxHashSet<BindingId> {
        AccumulatedParameters::of(&self.graph).found()
    }

    pub fn refused_at(&self) -> Vec<usize> {
        self.refusals_where(|_| true)
    }

    pub fn refused_by_a_stated_limit_at(&self) -> Vec<usize> {
        self.refusals_where(|cause| cause == RefusalCause::StatedLimit)
    }

    fn refusals_where(&self, wanted: impl Fn(RefusalCause) -> bool) -> Vec<usize> {
        let classes = SlotClasses::new(&self.graph, ParameterRule::WholeProgram);
        let calls = CallResults::of(&self.graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table =
            TextDecisionTable::decide(&self.graph, &classes, (&facts, &SlotListing::default()));
        let found = TextRefusals::new(&classes, &facts, &table).found();
        RefusalSites::new(&classes, &facts)
            .placed(found)
            .into_iter()
            .filter(|refusal| wanted(refusal.cause))
            .map(|refusal| refusal.flow.span.range().start)
            .collect()
    }

    fn node(&mut self, owner: &SlotOwner) -> NodeId {
        self.graph.nodes_mut().node(Slot::from(owner.clone()))
    }
}
