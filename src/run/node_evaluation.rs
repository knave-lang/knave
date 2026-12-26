use super::node::Node;
use super::panic::Panic;
use super::value::Value;

pub trait NodeEvaluation<'r> {
    fn value(&mut self, node: &'r Node) -> Evaluated;
}

pub enum Interruption {
    Recur,
    Return(Value),
    Panic(Panic),
}

pub type Evaluated<T = Value> = Result<T, Interruption>;

impl From<Panic> for Interruption {
    fn from(panic: Panic) -> Self {
        Self::Panic(panic)
    }
}
