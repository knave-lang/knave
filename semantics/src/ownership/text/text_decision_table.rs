use rustc_hash::{FxHashMap, FxHashSet};

use super::class_role::ClassRole;
use super::elements::element_agreement::ElementAgreement;
use super::elements::generic_elements::GenericElements;
use super::elements::inferred_texts::InferredTexts;
use super::flow_graph::FlowGraph;
use super::need::Need;
use super::node_id::NodeId;
use super::reaching_text::ReachingText;
use super::representation::Representation;
use super::slot::Slot;
use super::slot_classes::SlotClasses;
use super::slot_classes::class_roles::ClassRoles;
use super::slot_listing::SlotListing;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_facts::TextFacts;
use super::variable_text::VariableText;

pub struct TextDecisionTable<'g> {
    by_class: FxHashMap<NodeId, Representation>,
    by_slot: FxHashMap<&'g Slot, Representation>,
    unseen: FxHashMap<Slot, Representation>,
    viewed_elements: FxHashSet<NodeId>,
    generic: FxHashMap<&'g Slot, NodeId>,
    unsettled: Vec<(NodeId, Need)>,
}

impl<'g> TextDecisionTable<'g> {
    pub fn decide(
        graph: &'g FlowGraph,
        classes: &SlotClasses<'g>,
        (facts, listing): (&TextFacts<'_, 'g>, &SlotListing),
    ) -> Self {
        let inferred = InferredTexts::of(graph, listing);
        let roles = ClassRoles::of(classes);
        let mut by_class: FxHashMap<NodeId, Representation> = roles
            .iter()
            .map(|(class, role)| {
                let decided = if Self::lacks_owned_text(classes.need(*class), facts.at(*class)) {
                    Representation::Owned
                } else {
                    role.decide(facts.at(*class), |tied| facts.variable_text(tied))
                };
                let known = role.stands_without_text() || facts.at(*class) != ReachingText::NOTHING;
                let kept = if known {
                    None
                } else {
                    inferred.of_class(*class)
                };
                (*class, kept.unwrap_or(decided))
            })
            .collect();
        let mut elements = ElementAgreement::of(classes, facts);
        elements.settle(&mut by_class, &GenericElements::new(classes, facts));
        for (class, receiver) in Self::empty_beside_receivers(graph, classes, facts) {
            if let Some(received) = by_class.get(&receiver).copied() {
                by_class.insert(class, received);
            }
        }
        let by_slot = graph
            .nodes()
            .partition()
            .classes()
            .iter()
            .filter_map(|(class, members)| Some((by_class.get(class).copied()?, members)))
            .flat_map(|(decided, members)| {
                members
                    .iter()
                    .map(move |member| (graph.nodes().slot(*member), decided))
            })
            .collect();
        Self {
            by_slot,
            unseen: inferred.unseen(),
            generic: Self::generic_slots(classes),
            viewed_elements: elements.viewed(&by_class),
            unsettled: elements.unsettled(&by_class),
            by_class,
        }
    }

    fn lacks_owned_text(need: Option<Need>, reaching: ReachingText) -> bool {
        need == Some(Need::OwnedOrMixed)
            && reaching != ReachingText::NOTHING
            && !reaching.holds(ReachingText::OWNED)
    }

    fn generic_slots(classes: &SlotClasses<'g>) -> FxHashMap<&'g Slot, NodeId> {
        (classes.members().needing(Need::Generic).into_iter())
            .flat_map(|class| {
                (classes.members().nodes(class).iter())
                    .map(move |member| (classes.graph().nodes().slot(*member), class))
            })
            .collect()
    }

    fn empty_beside_receivers(
        graph: &FlowGraph,
        classes: &SlotClasses<'_>,
        facts: &TextFacts<'_, '_>,
    ) -> Vec<(NodeId, NodeId)> {
        (classes.graph().flows().iter())
            .filter_map(|flow| match flow.source {
                Source::Slot(node) if Self::is_element_of_a_local(graph.nodes().slot(node)) => {
                    Some((classes.class(node), classes.class(flow.target)))
                }
                _ => None,
            })
            .filter(|(class, receiver)| {
                facts.at(*class) == ReachingText::NOTHING
                    && facts.at(*receiver) != ReachingText::NOTHING
            })
            .collect()
    }

    fn is_element_of_a_local(slot: &Slot) -> bool {
        matches!(slot.owner(), SlotOwner::Local(_)) && !slot.is_whole()
    }

    pub fn of_class(&self, class: NodeId) -> Representation {
        self.by_class[&class]
    }

    pub fn generic_class(&self, slot: &Slot) -> Option<NodeId> {
        self.generic.get(slot).copied()
    }

    pub fn takes_views(&self, class: NodeId) -> bool {
        self.viewed_elements.contains(&class)
    }

    pub fn unsettled(&self, classes: &SlotClasses<'_>) -> Vec<(NodeId, Need)> {
        (self.unsettled.iter().copied())
            .filter(|(class, _)| matches!(classes.need(*class), None | Some(Need::Given)))
            .collect()
    }

    pub fn knows(&self, slot: &Slot) -> bool {
        self.by_slot.contains_key(slot)
    }

    pub fn of_slot(&self, slot: &Slot) -> Representation {
        if self.generic.contains_key(slot) {
            return Representation::Generic;
        }
        let known = self.by_slot.get(slot).or_else(|| self.unseen.get(slot));
        known.copied().unwrap_or_else(|| {
            ClassRole::unseen(slot).decide(ReachingText::NOTHING, |_| VariableText::default())
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::core::BindingId;
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::ownership::text::need::Need;
    use crate::ownership::text::reaching_text::ReachingText;
    use crate::ownership::text::representation::Representation;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::transfer::Transfer;

    #[test]
    fn a_parameter_moved_into_a_field_takes_its_callers_text() {
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::field()),
                Transfer::Move,
                1,
            );
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::StaticView
        );
    }

    #[test]
    fn a_parameter_lent_into_a_field_is_not_stored() {
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::field()),
                Transfer::Refer,
                1,
            );
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::View
        );
    }

    #[test]
    fn a_parameter_stored_through_two_locals_is_stored() {
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            )
            .flow(
                (FlowFixture::LOCAL, FlowFixture::OTHER_LOCAL),
                Transfer::Move,
                2,
            )
            .flow(
                (FlowFixture::OTHER_LOCAL, FlowFixture::field()),
                Transfer::Move,
                3,
            );
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::StaticView
        );
    }

    #[test]
    fn a_parameter_passed_to_an_owned_argument_is_stored() {
        let owned = SlotOwner::Argument(FlowFixture::site(80));
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow((FlowFixture::PARAMETER, owned.clone()), Transfer::Move, 1)
            .required(owned, Need::Owned);
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::StaticView
        );
    }

    #[test]
    fn a_parameter_passed_to_a_stored_parameter_is_stored() {
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::OTHER_PARAMETER),
                Transfer::Move,
                1,
            )
            .flow(
                (FlowFixture::OTHER_PARAMETER, FlowFixture::field()),
                Transfer::Move,
                2,
            );
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::StaticView
        );
    }

    #[test]
    fn a_parameter_a_write_changes_takes_its_callers_text() {
        let written = SlotOwner::Written(FlowFixture::site(60));
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .united(FlowFixture::PARAMETER, written);
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::StaticView
        );
    }

    #[test]
    fn a_read_only_parameter_passes_on_a_view_not_its_callers_text() {
        let flows = FlowFixture::default()
            .text(ReachingText::OWNED, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::LOCAL),
                Transfer::Move,
                1,
            );
        assert_eq!(
            flows.representation(FlowFixture::LOCAL),
            Representation::View
        );
    }

    #[test]
    fn a_tied_parameter_carries_its_callers_static_text() {
        let flows = FlowFixture::default()
            .text(ReachingText::STATIC, (FlowFixture::PARAMETER, 0))
            .flow(
                (FlowFixture::PARAMETER, FlowFixture::variable()),
                Transfer::Refer,
                1,
            )
            .text(ReachingText::OWNED, (FlowFixture::variable(), 2));
        assert_eq!(
            flows.representation(FlowFixture::PARAMETER),
            Representation::LentMixed
        );
    }

    #[test]
    fn a_result_decided_a_view_hands_its_caller_a_view() {
        let result = SlotOwner::Result(BindingId::from_index(9));
        let flows = FlowFixture::default()
            .text(ReachingText::LENT, (result.clone(), 0))
            .flow((result, FlowFixture::LOCAL), Transfer::Move, 1);
        assert_eq!(
            flows.representation(FlowFixture::LOCAL),
            Representation::View
        );
    }

    #[test]
    fn a_reference_a_template_builds_hands_its_caller_a_lent_value() {
        let built = SlotOwner::Value(FlowFixture::site(70));
        let flows = FlowFixture::default()
            .text(ReachingText::LENT, (built.clone(), 0))
            .flow((built, FlowFixture::LOCAL), Transfer::Move, 1);
        assert_eq!(
            flows.representation(FlowFixture::LOCAL),
            Representation::Lent
        );
    }

    #[test]
    fn an_unseen_field_is_owned_and_an_unseen_local_a_view() {
        let flows = FlowFixture::default();
        assert_eq!(
            flows.representation(FlowFixture::field()),
            Representation::Owned
        );
        assert_eq!(
            flows.representation(FlowFixture::LOCAL),
            Representation::View
        );
    }
}
