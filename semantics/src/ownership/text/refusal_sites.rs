use rustc_hash::FxHashSet;

use super::flow::Flow;
use super::need::Need;
use super::node_id::NodeId;
use super::refusal::Refusal;
use super::slot_classes::SlotClasses;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_facts::TextFacts;
use super::transfer::Transfer;

pub struct RefusalSites<'r, 'g> {
    classes: &'r SlotClasses<'g>,
    facts: &'r TextFacts<'r, 'g>,
}

impl<'r, 'g> RefusalSites<'r, 'g> {
    pub fn new(classes: &'r SlotClasses<'g>, facts: &'r TextFacts<'r, 'g>) -> Self {
        Self { classes, facts }
    }

    pub fn placed(&self, refusals: Vec<Refusal<'g>>) -> Vec<Refusal<'g>> {
        (refusals.into_iter())
            .flat_map(|refusal| self.relocate(refusal, &mut FxHashSet::default()))
            .collect()
    }

    fn relocate(&self, refusal: Refusal<'g>, passed: &mut FxHashSet<NodeId>) -> Vec<Refusal<'g>> {
        let written = match refusal.flow.source {
            Source::Slot(source) if self.stores_elsewhere(refusal.flow, source) => {
                let class = self.classes.class(source);
                if !passed.insert(class) {
                    return Vec::new();
                }
                (self.feeds(class, refusal.flow))
                    .flat_map(|flow| self.relocate(refusal.placed_at(flow), passed))
                    .collect()
            }
            _ => Vec::new(),
        };
        Self::or_unmoved(written, refusal)
    }

    fn or_unmoved(written: Vec<Refusal<'g>>, refusal: Refusal<'g>) -> Vec<Refusal<'g>> {
        if written.is_empty() {
            vec![refusal]
        } else {
            written
        }
    }

    fn stores_elsewhere(&self, flow: &Flow, source: NodeId) -> bool {
        flow.origin.is_generated() || self.moves_an_element(source, flow)
    }

    fn moves_an_element(&self, source: NodeId, flow: &Flow) -> bool {
        let (stored, target) = (
            self.classes.graph().nodes().slot(source),
            self.classes.graph().nodes().slot(flow.target),
        );
        flow.transfer == Transfer::Move
            && match stored.owner() {
                SlotOwner::Result(_) => false,
                SlotOwner::Value(_) => !stored.is_whole(),
                SlotOwner::Variable(..) => !stored.is_whole() || !target.is_whole(),
                _ => !stored.is_whole() && !self.copies(flow),
            }
    }

    fn copies(&self, flow: &Flow) -> bool {
        self.classes.need(self.classes.class(flow.target)) == Some(Need::OwnedOrMixed)
    }

    fn feeds(&self, class: NodeId, refused: &Flow) -> impl Iterator<Item = &'g Flow> + '_ {
        let refused = self.facts.arriving(refused);
        (self.classes.graph().flows().iter())
            .filter(move |flow| {
                !flow.origin.is_generated() && self.classes.class(flow.target) == class
            })
            .filter(move |flow| self.facts.arriving(flow).explains(refused))
    }
}
