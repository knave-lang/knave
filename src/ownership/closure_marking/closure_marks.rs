use rustc_hash::FxHashSet;

use super::sharing_closures::SharingClosures;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::marked_lambda_walk::MarkedLambdaWalk;
use crate::ownership::result_captures::ResultCaptures;
use crate::ownership::returned_closures::ReturnedClosures;
use crate::ownership::returned_lambdas::ReturnedLambdas;
use crate::types::{ClosureFacts, TypedProgram};

pub struct ClosureMarks<'s> {
    sharing: &'s SharingClosures,
    moves: ReturnedLambdas,
    result_captures: ResultCaptures,
    walk: MarkedLambdaWalk,
}

impl<'s> ClosureMarks<'s> {
    pub fn of(
        returned: &ReturnedClosures<'_>,
        sharing: &'s SharingClosures,
        program: &TypedProgram,
    ) -> Self {
        let moves = ReturnedLambdas::of(returned, program);
        let result_captures = ResultCaptures::of(returned);
        let marked: FxHashSet<_> = moves.marked().chain(result_captures.marked()).collect();
        Self {
            sharing,
            walk: MarkedLambdaWalk::new(marked, returned.nesting()),
            moves,
            result_captures,
        }
    }

    pub fn write(&self, program: &mut TypedProgram) {
        self.walk
            .write(program, |lambda, facts| self.write_facts(lambda, facts));
    }

    fn write_facts(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        self.moves.write(lambda, facts);
        self.result_captures.write(lambda, facts);
        if self.sharing.is_enclosed(lambda) {
            facts.capture_mode = facts.capture_mode.left_to_the_enclosing_closure();
        }
    }
}
