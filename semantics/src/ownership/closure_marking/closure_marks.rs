use rustc_hash::FxHashSet;

use super::taking_closures::TakingClosures;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::marked_lambda_walk::MarkedLambdaWalk;
use crate::ownership::result_captures::ResultCaptures;
use crate::ownership::returned_closures::ReturnedClosures;
use crate::ownership::returned_lambdas::ReturnedLambdas;
use crate::types::{ClosureFacts, TypedProgram};

pub struct ClosureMarks {
    moves: ReturnedLambdas,
    taking: TakingClosures,
    result_captures: ResultCaptures,
    walk: MarkedLambdaWalk,
}

impl ClosureMarks {
    pub fn of(returned: &ReturnedClosures<'_>, program: &TypedProgram) -> Self {
        let moves = ReturnedLambdas::of(returned, program);
        let taking = TakingClosures::of(returned, program);
        let result_captures = ResultCaptures::of(returned);
        let marked: FxHashSet<_> = (moves.marked())
            .chain(taking.marked())
            .chain(result_captures.marked())
            .collect();
        Self {
            walk: MarkedLambdaWalk::new(marked, returned.nesting()),
            moves,
            taking,
            result_captures,
        }
    }

    pub fn write(&self, program: &mut TypedProgram) {
        self.walk
            .write(program, |lambda, facts| self.write_facts(lambda, facts));
    }

    fn write_facts(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        self.moves.write(lambda, facts);
        self.taking.write(lambda, facts);
        self.result_captures.write(lambda, facts);
    }
}
