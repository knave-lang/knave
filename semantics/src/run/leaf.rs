use super::closure_node::ClosureNode;
use super::value::Value;

pub enum Leaf {
    Value(Value),
    Local(usize),
    Constant(usize),
    Closure(ClosureNode),
}
