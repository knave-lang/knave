use super::move_problem::MoveProblem;
use super::move_reconciliation::FoundMove;
use crate::types::TypedExpr;

pub struct DestructorMove<'p> {
    found: FoundMove,
    moved: Vec<&'p TypedExpr>,
}

impl<'p> DestructorMove<'p> {
    pub fn new(found: FoundMove, moved: Vec<&'p TypedExpr>) -> Self {
        Self { found, moved }
    }

    pub fn explains(&self, problem: &MoveProblem) -> bool {
        (problem.moved).is_some_and(|moved| self.moved.iter().any(|taken| moved.is(taken)))
    }

    pub fn into_found(self) -> FoundMove {
        self.found
    }
}
