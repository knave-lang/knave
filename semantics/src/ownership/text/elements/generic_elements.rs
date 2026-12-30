use rustc_hash::FxHashSet;

use crate::ownership::text::flow::Flow;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::reaching_text::ReachingText;
use crate::ownership::text::slot_classes::SlotClasses;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_facts::TextFacts;

pub struct GenericElements<'e, 'g> {
    classes: &'e SlotClasses<'g>,
    facts: &'e TextFacts<'e, 'g>,
}

impl<'e, 'g> GenericElements<'e, 'g> {
    pub fn new(classes: &'e SlotClasses<'g>, facts: &'e TextFacts<'e, 'g>) -> Self {
        Self { classes, facts }
    }

    pub fn among(&self, disputed: FxHashSet<NodeId>) -> FxHashSet<NodeId> {
        let mut generic: FxHashSet<NodeId> = (disputed.into_iter())
            .filter(|class| self.holds_only_read_elements(*class))
            .collect();
        loop {
            let needing_text: Vec<NodeId> = (self.classes.graph().flows().iter().enumerate())
                .filter_map(|(index, flow)| self.needing_text((index, flow), &generic))
                .collect();
            if needing_text.is_empty() {
                return generic;
            }
            for class in needing_text {
                generic.remove(&class);
            }
        }
    }

    fn holds_only_read_elements(&self, class: NodeId) -> bool {
        (self.classes.members().nodes(class).iter()).all(|member| {
            self.classes.graph().elements().are_declared_at(*member)
                || self
                    .classes
                    .graph()
                    .elements()
                    .marks()
                    .are_only_viewed_at(*member)
        })
    }

    fn needing_text(
        &self,
        (index, flow): (usize, &Flow),
        generic: &FxHashSet<NodeId>,
    ) -> Option<NodeId> {
        let target = self.classes.class(flow.target);
        let passes = self.classes.graph().elements().are_passed_by(index);
        let receives_text = generic.contains(&target)
            && !passes
            && self.facts.arriving(flow) != ReachingText::NOTHING;
        if receives_text {
            return Some(target);
        }
        let Source::Slot(node) = flow.source else {
            return None;
        };
        let class = self.classes.class(node);
        let stays_generic = passes && generic.contains(&target);
        (generic.contains(&class)
            && !stays_generic
            && !self
                .classes
                .graph()
                .elements()
                .marks()
                .are_only_viewed_at(node))
        .then_some(class)
    }
}
