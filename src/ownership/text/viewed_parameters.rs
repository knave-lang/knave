use rustc_hash::FxHashSet;

use super::call_results::CallResults;
use super::class_scope::ClassScope;
use super::deciding_classes::DecidingClasses;
use super::escaping_parameters::EscapingParameters;
use super::flow_graph::FlowGraph;
use super::function_positions::FunctionPositions;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_classes::SlotClasses;
use super::slot_owner::SlotOwner;
use super::text_decision_table::TextDecisionTable;
use super::text_facts::TextFacts;
use super::text_refusals::TextRefusals;
use crate::core::BindingId;

pub struct ViewedParameters<'v> {
    graph: &'v FlowGraph,
    lent: &'v FxHashSet<BindingId>,
    wrapped: &'v FunctionPositions,
}

impl<'v> ViewedParameters<'v> {
    pub fn new(
        graph: &'v FlowGraph,
        lent: &'v FxHashSet<BindingId>,
        wrapped: &'v FunctionPositions,
    ) -> Self {
        Self {
            graph,
            lent,
            wrapped,
        }
    }

    pub fn decided(&self) -> FxHashSet<BindingId> {
        let deciding = DecidingClasses::new(self.graph).of(self.lent);
        self.decided_within(ClassScope::Within(deciding))
    }

    pub fn decided_within(&self, scope: ClassScope) -> FxHashSet<BindingId> {
        let classes = SlotClasses::new(self.graph, scope);
        let calls = CallResults::of(self.graph, &classes);
        let facts = TextFacts::spread(&classes, &calls);
        let table = TextDecisionTable::decide(self.graph, &classes, &facts);
        let refused = TextRefusals::new(&classes, &facts, &table).refused_parameters(self.graph);
        let escaping = EscapingParameters::new(self.graph, self.wrapped).found(self.lent);
        (self.lent.iter().copied())
            .filter(|parameter| {
                table.of_slot(&Slot::from(SlotOwner::Parameter(*parameter))) == Representation::View
            })
            .filter(|parameter| !refused.contains(parameter) && !escaping.contains(parameter))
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
    fn a_refusal_upstream_of_a_lent_parameter_decides_it_alike_in_each_scope() {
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
        let (whole, reached) = flows.viewed_in_each_scope();
        assert_eq!(flows.refused_at(), vec![4]);
        assert_eq!(whole, reached);
        assert!(reached.contains(&FlowFixture::PARAMETER_BINDING));
    }
}
