use rustc_hash::FxHashMap;

use crate::ownership::text::flow_graph::FlowGraph;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_listing::SlotListing;

pub struct InferredTexts {
    by_class: FxHashMap<NodeId, Representation>,
    unseen: FxHashMap<Slot, Representation>,
}

impl InferredTexts {
    pub fn of(graph: &FlowGraph, listing: &SlotListing) -> Self {
        let mut texts = Self {
            by_class: FxHashMap::default(),
            unseen: FxHashMap::default(),
        };
        for listed in listing.sections().iter().flat_map(|section| &section.slots) {
            if listed.slot.is_stored_place() {
                continue;
            }
            match graph.nodes().known(&listed.slot) {
                Some(node) => {
                    let class = graph.nodes().partition().class(node);
                    texts.by_class.entry(class).or_insert(listed.written);
                }
                None => {
                    texts.unseen.insert(listed.slot.clone(), listed.written);
                }
            }
        }
        texts
    }

    pub fn of_class(&self, class: NodeId) -> Option<Representation> {
        self.by_class.get(&class).copied()
    }

    pub fn unseen(self) -> FxHashMap<Slot, Representation> {
        self.unseen
    }
}
