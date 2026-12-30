use super::PairPart;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::text_value::TextValue;

#[derive(Clone, Default)]
pub struct PartFlows {
    pairs: Vec<PairPart>,
    holders: Vec<HeldText>,
    lent_fields: Vec<NodeId>,
}

#[derive(Clone)]
pub struct HeldText {
    pub read: Vec<NodeId>,
    pub held: Vec<NodeId>,
}

impl PartFlows {
    pub fn add_a_pair(&mut self, part: PairPart) {
        self.add_held_text(part.read.clone(), &part.stored);
        self.pairs.push(part);
    }

    pub fn add_held_text(&mut self, read: Vec<NodeId>, holder: &TextValue) {
        let held: Vec<NodeId> = holder.nodes().collect();
        if !read.is_empty() && !held.is_empty() {
            self.holders.push(HeldText { read, held });
        }
    }

    pub fn add_a_lent_field(&mut self, field: NodeId) {
        self.lent_fields.push(field);
    }

    pub fn extend(&mut self, others: Self) {
        self.pairs.extend(others.pairs);
        self.holders.extend(others.holders);
        self.lent_fields.extend(others.lent_fields);
    }

    pub fn pairs(&self) -> &[PairPart] {
        &self.pairs
    }

    pub fn holders(&self) -> &[HeldText] {
        &self.holders
    }

    pub fn lent_fields(&self) -> &[NodeId] {
        &self.lent_fields
    }
}
