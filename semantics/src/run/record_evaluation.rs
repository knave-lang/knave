use super::interruption::Evaluated;
use super::node::{Construction, Node, RecordNode};
use super::node_evaluation::NodeEvaluation;
use super::update_order::UpdateOrder;
use super::value::Value;

pub struct RecordEvaluation<'e, 'r> {
    nodes: &'e mut dyn NodeEvaluation<'r>,
}

impl<'e, 'r> RecordEvaluation<'e, 'r> {
    pub fn new(nodes: &'e mut dyn NodeEvaluation<'r>) -> Self {
        Self { nodes }
    }

    pub fn construct(&mut self, construction: &'r Construction) -> Evaluated {
        match construction {
            Construction::New(record) => self.record(record),
            Construction::Update(base, order, parts) => self.update(base, *order, parts),
        }
    }

    fn record(&mut self, record: &'r RecordNode) -> Evaluated {
        let mut parts = vec![Value::Unit; record.parts.len()];
        for (part, value) in self.changes(&record.parts)? {
            parts[part] = value;
        }
        Ok(Value::record(record.variant, parts))
    }

    fn update(
        &mut self,
        base: &'r Node,
        order: UpdateOrder,
        changed: &'r [(usize, Node)],
    ) -> Evaluated {
        let (mut parts, changed) = match order {
            UpdateOrder::BaseFirst => {
                let parts = self.parts_of(base)?;
                (parts, self.changes(changed)?)
            }
            UpdateOrder::PartsFirst => {
                let changed = self.changes(changed)?;
                (self.parts_of(base)?, changed)
            }
        };
        for (part, value) in changed {
            parts[part] = value;
        }
        Ok(Value::record(Value::STRUCT_VARIANT, parts))
    }

    fn parts_of(&mut self, base: &'r Node) -> Evaluated<Vec<Value>> {
        let base = self.nodes.value(base)?;
        Ok(base.as_record().parts.clone())
    }

    fn changes(&mut self, nodes: &'r [(usize, Node)]) -> Evaluated<Vec<(usize, Value)>> {
        (nodes.iter())
            .map(|(part, node)| Ok((*part, self.nodes.value(node)?)))
            .collect()
    }
}
