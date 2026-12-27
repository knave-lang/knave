use rustc_hash::FxHashSet;

use super::lambda_address::LambdaAddress;
use super::loans::OuterUses;
use super::marked_lambda_walk::MarkedLambdaWalk;
use super::result_captures::ResultCaptures;
use super::returned_closures::ReturnedClosures;
use super::returned_lambdas::ReturnedLambdas;
use crate::types::{ClosureFacts, TypedProgram};

pub struct ClosureMarks {
    moves: ReturnedLambdas,
    result_captures: ResultCaptures,
    walk: MarkedLambdaWalk,
}

impl ClosureMarks {
    pub fn of(returned: &ReturnedClosures<'_>, program: &TypedProgram) -> Self {
        let outer_uses = OuterUses::default();
        let moves = ReturnedLambdas::of(returned, program, &outer_uses);
        let result_captures = ResultCaptures::of(returned, &outer_uses);
        let marked: FxHashSet<_> = moves.marked().chain(result_captures.marked()).collect();
        Self {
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
    }
}
