use super::chosen_flow::ChosenFlow;
use super::held_locals::HeldLocals;
use crate::types::TypedLambda;

pub trait ClosureFlows {
    fn flow_of(&self, lambda: &TypedLambda, starts: HeldLocals) -> ChosenFlow;
}
