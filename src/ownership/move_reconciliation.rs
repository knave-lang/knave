use super::closure_kind_refusals::ClosureKindRefusals;
use super::destructor_move::DestructorMove;
use super::destructor_moves::DestructorMoves;
use super::found_move::FoundMove;
use super::move_causes::MoveCauses;
use super::move_problem::MoveProblem;
use super::part_move_reports::PartMoveReports;
use crate::diagnostic::Diagnostics;
use crate::types::TypedExpr;

pub struct MoveReconciliation<'p> {
    causes: MoveCauses<'p>,
    destructors: Option<DestructorMoves<'p>>,
    closure_kinds: ClosureKindRefusals,
}

pub struct ReconciledMoves {
    pub refusals: Diagnostics,
    pub part_moves: PartMoveReports,
}

impl<'p> MoveReconciliation<'p> {
    pub(super) fn new(
        causes: MoveCauses<'p>,
        destructors: Option<DestructorMoves<'p>>,
        closure_kinds: ClosureKindRefusals,
    ) -> Self {
        Self {
            causes,
            destructors,
            closure_kinds,
        }
    }

    pub fn of(&self, value: &'p TypedExpr, problems: Vec<MoveProblem>) -> ReconciledMoves {
        let out_of_destructors = self.out_of_destructors(value);
        let unexplained = (problems.into_iter())
            .filter(|problem| !(out_of_destructors.iter()).any(|moved| moved.explains(problem)))
            .map(|problem| self.with_cause(problem, value));
        let (refusals, mut part_moves) = PartMoveReports::of(unexplained).split_decided();
        let refused = (out_of_destructors.into_iter()).map(DestructorMove::into_found);
        part_moves.extend(PartMoveReports::of(refused));
        ReconciledMoves {
            refusals,
            part_moves,
        }
    }

    fn out_of_destructors(&self, value: &'p TypedExpr) -> Vec<DestructorMove<'p>> {
        (self.destructors.iter())
            .flat_map(|destructors| destructors.check(value))
            .collect()
    }

    fn with_cause(&self, problem: MoveProblem, value: &TypedExpr) -> FoundMove {
        FoundMove {
            is_decided: problem.is_decided && self.closure_kinds.are_decided_by(&problem, value),
            diagnostic: self.causes.explained(problem, value),
        }
    }
}
