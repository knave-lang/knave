use rustc_hash::FxHashSet;

use super::call_results::CallResults;
use super::escaping_parameters::EscapingParameters;
use super::flow_graph::FlowGraph;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_classes::SlotClasses;
use super::slot_owner::SlotOwner;
use super::text_decision_table::TextDecisionTable;
use super::text_facts::TextFacts;
use super::text_refusals::TextRefusals;
use super::wrapped_text_slots::WrappedTextSlots;
use crate::core::BindingId;

pub struct ViewedParameters<'v> {
    graph: &'v FlowGraph,
    lent: &'v FxHashSet<BindingId>,
    wrapped: &'v WrappedTextSlots,
}

impl<'v> ViewedParameters<'v> {
    const LENT_TEXT: ReachingText = ReachingText::LENT.with(ReachingText::LENT_MIXED);

    pub fn new(
        graph: &'v FlowGraph,
        lent: &'v FxHashSet<BindingId>,
        wrapped: &'v WrappedTextSlots,
    ) -> Self {
        Self {
            graph,
            lent,
            wrapped,
        }
    }

    pub fn decided(&self) -> FxHashSet<BindingId> {
        let classes = SlotClasses::new(self.graph);
        let calls = CallResults::of(self.graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table = TextDecisionTable::decide(self.graph, &classes, &facts);
        let refused = TextRefusals::new(&classes, &facts, &table).refused_parameters(self.graph);
        let escaping = EscapingParameters::new(self.graph, self.wrapped).found(self.lent);
        let tied_to_loans = self.tied_to_lent_text(&classes, &facts);
        (self.lent.iter().copied())
            .filter(|parameter| {
                table.of_slot(&Slot::from(SlotOwner::Parameter(*parameter))) == Representation::View
            })
            .filter(|parameter| !refused.contains(parameter) && !escaping.contains(parameter))
            .filter(|parameter| !tied_to_loans.contains(parameter))
            .collect()
    }

    fn tied_to_lent_text(&self, classes: &SlotClasses, facts: &TextFacts) -> FxHashSet<BindingId> {
        let members = self.graph.partition().classes();
        (classes.roles().into_iter())
            .filter(|(_, role)| {
                (role.tied_variable())
                    .is_some_and(|variable| facts.at(variable).holds(Self::LENT_TEXT))
            })
            .flat_map(|(class, _)| &members[&class])
            .filter_map(|member| self.graph.slot(*member).parameter())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::ownership::text::need::Need;
    use crate::ownership::text::reaching_text::ReachingText;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::transfer::Transfer;

    #[test]
    fn a_refusal_upstream_of_a_lent_parameter_leaves_it_a_view() {
        let owned = SlotOwner::Argument(FlowFixture::span(80));
        let flows = FlowFixture::default()
            .required(owned.clone(), Need::Owned)
            .text(ReachingText::STATIC, (owned.clone(), 4))
            .flow((owned, FlowFixture::PARAMETER), Transfer::Refer, 5)
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::variable()),
                Transfer::Refer,
                6,
            )
            .text(ReachingText::OWNED, (FlowFixture::OTHER_LOCAL, 7))
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::field()),
                Transfer::Move,
                8,
            );
        assert_eq!(flows.refused_at(), vec![4]);
        assert!(flows.viewed().contains(&FlowFixture::PARAMETER_BINDING));
    }
}
