mod found_move;
mod move_causes;

pub use found_move::{FoundMove, MovedParameter};
pub use move_causes::MoveCauses;

use super::destructor_move::DestructorMove;
use super::destructor_moves::DestructorMoves;
use super::move_report::MoveReport;
use super::part_move_reports::PartMoveReports;
use crate::types::{InferredCopies, TypedDefinition, TypedExpr};

pub struct MoveReconciliation<'p> {
    causes: MoveCauses<'p>,
    destructors: Option<DestructorMoves<'p>>,
}

#[derive(Default)]
pub struct ReconciledMoves {
    pub inferred_copies: InferredCopies,
    pub decided: Vec<FoundMove>,
    pub part_moves: PartMoveReports,
}

impl ReconciledMoves {
    pub fn extend(&mut self, other: Self) {
        self.inferred_copies.extend(other.inferred_copies);
        self.decided.extend(other.decided);
        self.part_moves.extend(other.part_moves);
    }
}

impl<'p> MoveReconciliation<'p> {
    pub fn new(causes: MoveCauses<'p>, destructors: Option<DestructorMoves<'p>>) -> Self {
        Self {
            causes,
            destructors,
        }
    }

    pub fn of(&self, definition: &'p TypedDefinition, report: MoveReport) -> ReconciledMoves {
        let out_of_destructors = self.out_of_destructors(&definition.value);
        let (decided, undecided): (Vec<_>, Vec<_>) = (report.problems.into_iter())
            .filter(|problem| !(out_of_destructors.iter()).any(|moved| moved.explains(problem)))
            .map(|problem| self.causes.explained(problem, definition))
            .partition(|found| found.is_decided);
        let mut part_moves = PartMoveReports::of(undecided.into_iter());
        let refused = (out_of_destructors.into_iter()).map(DestructorMove::into_found);
        part_moves.extend(PartMoveReports::of(refused));
        ReconciledMoves {
            inferred_copies: report.inferred_copies,
            decided,
            part_moves,
        }
    }

    fn out_of_destructors(&self, value: &'p TypedExpr) -> Vec<DestructorMove<'p>> {
        (self.destructors.iter())
            .flat_map(|destructors| destructors.check(value))
            .collect()
    }
}
