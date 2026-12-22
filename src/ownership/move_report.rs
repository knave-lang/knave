use super::move_problem::MoveProblem;
use crate::types::InferredCopies;

#[derive(Default)]
pub struct MoveReport {
    pub problems: Vec<MoveProblem>,
    pub inferred_copies: InferredCopies,
}
