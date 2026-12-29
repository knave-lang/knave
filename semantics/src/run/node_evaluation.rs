use super::interruption::Evaluated;
use super::node::Node;

pub trait NodeEvaluation<'r> {
    fn value(&mut self, node: &'r Node) -> Evaluated;
}
