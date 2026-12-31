use super::destructor_move::DestructorMove;
use super::destructor_moves::DestructorMoves;
use super::found_move::FoundMove;
use super::move_causes::MoveCauses;
use super::move_problem::MoveProblem;
use super::move_report::MoveReport;
use super::part_move_reports::PartMoveReports;
use crate::diagnostic::Diagnostics;
use crate::types::{InferredCopies, TypedDefinition, TypedExpr};

pub struct MoveReconciliation<'p> {
    causes: MoveCauses<'p>,
    destructors: Option<DestructorMoves<'p>>,
}

#[derive(Default)]
pub struct ReconciledMoves {
    pub inferred_copies: InferredCopies,
    pub refusals: Diagnostics,
    pub part_moves: PartMoveReports,
}

impl ReconciledMoves {
    pub fn extend(&mut self, other: Self) {
        self.inferred_copies.extend(other.inferred_copies);
        self.refusals.extend(other.refusals);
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

    pub fn of_each(
        &self,
        reports: impl Iterator<Item = (&'p TypedDefinition, MoveReport)>,
    ) -> ReconciledMoves {
        let mut moves = ReconciledMoves::default();
        for (definition, report) in reports {
            moves.extend(self.of(definition, report));
        }
        moves
    }

    pub fn of(&self, definition: &'p TypedDefinition, report: MoveReport) -> ReconciledMoves {
        let out_of_destructors = self.out_of_destructors(&definition.value);
        let unexplained = (report.problems.into_iter())
            .filter(|problem| !(out_of_destructors.iter()).any(|moved| moved.explains(problem)))
            .map(|problem| self.with_cause(problem, definition));
        let (refusals, mut part_moves) = PartMoveReports::of(unexplained).split_decided();
        let refused = (out_of_destructors.into_iter()).map(DestructorMove::into_found);
        part_moves.extend(PartMoveReports::of(refused));
        ReconciledMoves {
            inferred_copies: report.inferred_copies,
            refusals,
            part_moves,
        }
    }

    fn out_of_destructors(&self, value: &'p TypedExpr) -> Vec<DestructorMove<'p>> {
        (self.destructors.iter())
            .flat_map(|destructors| destructors.check(value))
            .collect()
    }

    fn with_cause(&self, problem: MoveProblem, definition: &TypedDefinition) -> FoundMove {
        FoundMove {
            is_decided: problem.is_decided,
            diagnostic: self.causes.explained(problem, definition),
        }
    }
}
