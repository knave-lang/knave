use rustc_hash::FxHashSet;

use super::call_results::CallResults;
use super::escaping_parameters::EscapingParameters;
use super::flow_graph::FlowGraph;
use super::parameter_rule::ParameterRule;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_classes::SlotClasses;
use super::slot_listing::SlotListing;
use super::slot_owner::SlotOwner;
use super::text_decision_table::TextDecisionTable;
use super::text_facts::TextFacts;
use super::text_refusals::TextRefusals;
use super::wrapped_text_slots::WrappedTextSlots;
use crate::core::BindingId;

pub struct ViewedParameters<'v> {
    graph: &'v FlowGraph,
    lent: &'v FxHashSet<BindingId>,
    viewed: &'v FxHashSet<BindingId>,
    wrapped: &'v WrappedTextSlots,
}

impl<'v> ViewedParameters<'v> {
    pub fn new(
        graph: &'v FlowGraph,
        (lent, viewed): (&'v FxHashSet<BindingId>, &'v FxHashSet<BindingId>),
        wrapped: &'v WrappedTextSlots,
    ) -> Self {
        Self {
            graph,
            lent,
            viewed,
            wrapped,
        }
    }

    pub fn decided(&self) -> FxHashSet<BindingId> {
        let escaping =
            EscapingParameters::new(self.graph, self.viewed, self.wrapped).found(self.lent);
        let mut staying_lent = self.lent.intersection(&escaping).copied().collect();
        loop {
            let viewed = self.viewed_beside(&staying_lent);
            let unviewed: FxHashSet<BindingId> = self.lent.difference(&viewed).copied().collect();
            if unviewed == staying_lent {
                return viewed;
            }
            staying_lent = unviewed;
        }
    }

    fn viewed_beside(&self, staying_lent: &FxHashSet<BindingId>) -> FxHashSet<BindingId> {
        let classes = SlotClasses::new(
            self.graph,
            ParameterRule::PerFunction {
                settled: self.settled_beside(staying_lent),
            },
        );
        let calls = CallResults::of(self.graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table =
            TextDecisionTable::decide(self.graph, &classes, (&facts, &SlotListing::default()));
        let refused = TextRefusals::new(&classes, &facts, &table).refused_parameters();
        (self.lent.iter().copied())
            .filter(|parameter| {
                table.of_slot(&Slot::from(SlotOwner::Parameter(*parameter))) == Representation::View
            })
            .filter(|parameter| !refused.contains(parameter) && !staying_lent.contains(parameter))
            .collect()
    }

    fn settled_beside(&self, staying_lent: &FxHashSet<BindingId>) -> FxHashSet<BindingId> {
        (self.graph.nodes().partition().classes().values())
            .flatten()
            .filter_map(|node| self.graph.nodes().slot(*node).parameter())
            .filter(|parameter| !self.lent.contains(parameter) || staying_lent.contains(parameter))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use crate::core::BindingId;
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::ownership::text::need::Need;
    use crate::ownership::text::reaching_text::ReachingText;
    use crate::ownership::text::representation::Representation;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::transfer::Transfer;

    #[test]
    fn a_refusal_upstream_of_a_lent_parameter_leaves_it_a_view() {
        let owned = SlotOwner::Argument(FlowFixture::site(80));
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

    #[test]
    fn a_parameter_stored_through_a_local_stays_lent() {
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Refer,
                1,
            )
            .flow(
                (FlowFixture::LOCAL, FlowFixture::field()),
                Transfer::Refer,
                2,
            );
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::View
        );
        assert!(flows.viewed().is_empty());
    }

    #[test]
    fn a_parameter_that_another_function_takes_is_a_view_when_that_one_is() {
        let taker = BindingId::from_index(77);
        let flows = FlowFixture::default().flow(
            (FlowFixture::PARAMETER, SlotOwner::Parameter(taker)),
            Transfer::Refer,
            1,
        );
        assert!(flows.viewed().is_empty());
        assert!(
            (flows.viewed_beside(&FxHashSet::from_iter([taker])))
                .contains(&FlowFixture::PARAMETER_BINDING)
        );
    }
}
