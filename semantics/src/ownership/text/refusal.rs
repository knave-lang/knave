use super::flow::Flow;
use super::node_id::NodeId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefusalCause {
    Rule,
    StatedLimit,
}

#[derive(Clone, Copy, Debug)]
pub struct Refusal<'g> {
    pub flow: &'g Flow,
    pub cause: RefusalCause,
    pub needed_by: NodeId,
}

impl<'g> Refusal<'g> {
    pub fn new(flow: &'g Flow, cause: RefusalCause) -> Self {
        Self {
            flow,
            cause,
            needed_by: flow.target,
        }
    }

    pub fn placed_at(self, flow: &'g Flow) -> Self {
        Self { flow, ..self }
    }
}
