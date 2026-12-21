use super::lambda_address::LambdaAddress;
use super::marked_lambda_walk::MarkedLambdaWalk;
use super::result_captures::ResultCaptures;
use super::returned_closures::ReturnedClosures;
use super::returned_lambdas::ReturnedLambdas;
use crate::types::{ClosureFacts, TypedProgram};

pub struct ClosureMarks {
    moves: ReturnedLambdas,
    result_captures: ResultCaptures,
}

impl ClosureMarks {
    pub fn mark(program: &mut TypedProgram) {
        let marks = Self::of(program);
        let marked = marks.moves.marked().chain(marks.result_captures.marked());
        MarkedLambdaWalk::of(program, marked.collect())
            .write(program, |lambda, facts| marks.write(lambda, facts));
    }

    fn of(program: &TypedProgram) -> Self {
        let returned = ReturnedClosures::of(program);
        Self {
            moves: ReturnedLambdas::of(&returned, program),
            result_captures: ResultCaptures::of(&returned),
        }
    }

    fn write(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        self.moves.write(lambda, facts);
        self.result_captures.write(lambda, facts);
    }
}
