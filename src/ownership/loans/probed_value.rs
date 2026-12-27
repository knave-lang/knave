use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbedValue {
    Item,
    Capture(BindingId),
}
