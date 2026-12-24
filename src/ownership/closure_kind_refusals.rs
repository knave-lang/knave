use super::move_problem::MoveProblem;
use super::part_move_reports::PartMoveReports;
use super::subtree::Subtree;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::types::{InferredCopies, TypedExpr};

#[derive(Clone, Copy)]
pub(super) struct ClosureKindRefusals {
    may_change: bool,
}

impl ClosureKindRefusals {
    pub(super) fn under(inferred_copies: &InferredCopies) -> Self {
        Self {
            may_change: !inferred_copies.is_empty(),
        }
    }

    pub(super) fn are_decided_by(&self, problem: &MoveProblem, body: &TypedExpr) -> bool {
        !(self.may_change && Self::moves_a_closure(problem, body))
    }

    pub(super) fn withdraw_undecided(&self, refusals: &mut Diagnostics) -> PartMoveReports {
        if !self.may_change {
            return PartMoveReports::default();
        }
        let undecided = (refusals.into_iter())
            .filter(|refusal| Self::rests_on_a_kind(refusal))
            .cloned()
            .collect();
        refusals.retain(|refusal| !Self::rests_on_a_kind(refusal));
        PartMoveReports::undecided(undecided)
    }

    fn moves_a_closure(problem: &MoveProblem, body: &TypedExpr) -> bool {
        problem.moved.is_some_and(|moved| {
            (Subtree::of(body).into_iter()).any(|read| moved.is(read) && read.ty.holds_function())
        })
    }

    fn rests_on_a_kind(refusal: &Diagnostic) -> bool {
        let of_kinds = [
            DiagnosticCode::CLOSURE_KIND_MISMATCH,
            DiagnosticCode::MOVED_WHILE_LENT,
        ];
        refusal.code().is_some_and(|code| of_kinds.contains(code))
    }
}
