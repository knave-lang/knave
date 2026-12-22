use rustc_hash::FxHashSet;

use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use super::marked_lambda_walk::MarkedLambdaWalk;
use super::result_captures::ResultCaptures;
use super::returned_closures::ReturnedClosures;
use super::returned_lambdas::ReturnedLambdas;
use super::sunk_closures::SunkClosures;
use crate::types::{ClosureFacts, TypedProgram};

pub struct ClosureMarks {
    moves: ReturnedLambdas,
    result_captures: ResultCaptures,
}

impl ClosureMarks {
    pub fn mark(program: &mut TypedProgram) {
        let nesting = LambdaNesting::of(program);
        let returned = ReturnedClosures::of(&nesting, program);
        let sunk = SunkClosures::of(&returned, &nesting, program);
        if sunk.is_empty() {
            let marks = Self::of(&returned, program);
            let walk = MarkedLambdaWalk::new(marks.marked(), &nesting);
            walk.write(program, |lambda, facts| marks.write(lambda, facts));
        } else {
            sunk.sink(program);
            Self::mark(program);
        }
    }

    fn of(returned: &ReturnedClosures<'_>, program: &TypedProgram) -> Self {
        Self {
            moves: ReturnedLambdas::of(returned, program),
            result_captures: ResultCaptures::of(returned),
        }
    }

    fn marked(&self) -> FxHashSet<LambdaAddress> {
        self.moves
            .marked()
            .chain(self.result_captures.marked())
            .collect()
    }

    fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        self.moves.write(lambda, facts);
        self.result_captures.write(lambda, facts);
    }
}
