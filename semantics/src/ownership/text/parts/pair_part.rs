use crate::ownership::text::flow_origin::FlowOrigin;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::text_value::TextValue;

#[derive(Clone)]
pub struct PairPart {
    pub slot: Slot,
    pub read: Vec<NodeId>,
    pub stored: TextValue,
    pub origin: FlowOrigin,
}
